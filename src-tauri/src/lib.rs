mod env_guard;
mod health_checker;
mod local_vpn;
mod mihomo_manager;
mod models;
mod safe_mode;
mod sysproxy;
mod templates;

use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use chrono::Utc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::models::{
    DetectedLocalVpn, DryRunBundle, EnvGuardStatus, EnvironmentSafety, HealthCheckReport,
    IspLandingConfig, IspProtocol, LocalVpnConfig, LocalVpnKind, LocalVpnQuickSetupInput,
    PortProbeResult, RelayMode, RoutingMode, ServerProfile, ShieldStatus,
};

const CLAUDE_CHECK_WINDOW_LABEL: &str = "claude-ip-check";
const CLAUDE_CHECK_URL: &str = "https://ip.net.coffee/claude/";

struct AppRuntimeState {
    mihomo_child: Mutex<Option<Child>>,
    routing_mode: Mutex<RoutingMode>,
    last_message: Mutex<String>,
    is_quitting: AtomicBool,
}

impl Default for AppRuntimeState {
    fn default() -> Self {
        Self {
            mihomo_child: Mutex::new(None),
            routing_mode: Mutex::new(RoutingMode::Rule),
            last_message: Mutex::new("填写静态 ISP 即可一键开启防泄漏护盾".to_string()),
            is_quitting: AtomicBool::new(false),
        }
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn cleanup_runtime(app: &AppHandle) {
    let state = app.state::<AppRuntimeState>();
    if let Ok(mut child) = state.mihomo_child.lock() {
        mihomo_manager::stop_mihomo_child(&mut child);
    }
    if safe_mode::assert_mutations_allowed().is_ok() {
        let runtime = mihomo_manager::get_runtime_dir();
        let _ = sysproxy::restore_system_proxy(&runtime, mihomo_manager::ISOLATED_MIXED_PORT);
    }
}

#[tauri::command]
fn get_environment_safety() -> EnvironmentSafety {
    let mihomo = mihomo_manager::find_mihomo_binary().map(|p| p.to_string_lossy().to_string());
    let app_dir = mihomo_manager::get_app_data_dir()
        .to_string_lossy()
        .to_string();
    safe_mode::detect_environment_safety(mihomo, app_dir)
}

#[tauri::command]
async fn detect_local_vpn() -> DetectedLocalVpn {
    tokio::task::spawn_blocking(|| {
        local_vpn::detect_local_vpn(&mihomo_manager::get_runtime_dir())
    })
    .await
    .unwrap_or_else(|_| DetectedLocalVpn {
        detected: false,
        kind: LocalVpnKind::Direct,
        protocol: IspProtocol::Http,
        host: "direct".to_string(),
        port: 0,
        process_name: None,
        raw_system_proxy: None,
        tun_adapters: Vec::new(),
        detail: "检测本机网络环境时发生异常，将默认使用直连网络模式或请点击「重新检测」。"
            .to_string(),
    })
}

#[tauri::command]
async fn setup_local_vpn_isp(
    input: LocalVpnQuickSetupInput,
    state: State<'_, AppRuntimeState>,
) -> Result<ServerProfile, String> {
    let mut isp = input.isp_landing;
    isp.enabled = true;
    isp.server = isp.server.trim().to_string();
    if isp.server.is_empty() || isp.port == 0 {
        return Err("请填写有效的静态 ISP 地址与端口。".to_string());
    }

    let local_cfg = if let Some(custom) = input.local_vpn {
        custom
    } else {
        let detected = tokio::task::spawn_blocking(|| {
            local_vpn::detect_local_vpn(&mihomo_manager::get_runtime_dir())
        })
        .await
        .map_err(|e| format!("扫描本机网络环境失败: {e}"))?;

        if detected.detected {
            LocalVpnConfig {
                kind: detected.kind,
                protocol: detected.protocol,
                host: detected.host,
                port: detected.port,
                process_name: detected.process_name.clone(),
                label: Some(detected.detail),
            }
        } else {
            LocalVpnConfig {
                kind: LocalVpnKind::Direct,
                protocol: IspProtocol::Http,
                host: "direct".to_string(),
                port: 0,
                process_name: None,
                label: Some("直连网络（无前置代理）".to_string()),
            }
        }
    };

    // Real wire-level auto-detection of HTTP vs SOCKS5 (zero manual selection needed!)
    isp.protocol = local_vpn::auto_detect_isp_protocol(&isp, &local_cfg).await;

    let (relay_mode, relay_target) = match local_cfg.kind {
        LocalVpnKind::LocalProxy => (
            RelayMode::LocalVpn,
            format!("{}:{}", local_cfg.host.trim(), local_cfg.port),
        ),
        LocalVpnKind::TunPassthrough => (RelayMode::LocalVpn, "local-tun-vpn".to_string()),
        LocalVpnKind::Direct => (RelayMode::Direct, "direct-network".to_string()),
    };

    let label = input
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("静态 ISP 护盾 ({})", isp.server));

    let profile = ServerProfile {
        relay_mode,
        local_vpn: Some(local_cfg),
        label,
        server_ip: relay_target,
        created_at: Utc::now().to_rfc3339(),
        isp_landing: Some(isp),
        routing_mode: input.routing_mode.clone(),
    };

    if let Ok(mut mode_guard) = state.routing_mode.lock() {
        *mode_guard = input.routing_mode;
    }

    mihomo_manager::save_profile_to_disk(&profile)?;

    // Immediately harden browser WebRTC + sync OS timezone to match ISP geolocation (fallback: America/Los_Angeles)
    if safe_mode::assert_mutations_allowed().is_ok() {
        let runtime_dir = mihomo_manager::get_runtime_dir();
        let isp_host = profile
            .active_isp()
            .map(|i| i.server.clone())
            .unwrap_or_default();
        if let Ok(env_st) =
            env_guard::apply_for_isp(&runtime_dir, &isp_host, profile.local_vpn.as_ref()).await
        {
            if let Ok(mut msg) = state.last_message.lock() {
                *msg = env_st.detail;
            }
        }
    }

    Ok(profile)
}

#[tauri::command]
fn load_profile() -> Result<Option<ServerProfile>, String> {
    mihomo_manager::load_saved_profile()
}

#[tauri::command]
async fn save_profile(
    profile: ServerProfile,
    state: State<'_, AppRuntimeState>,
) -> Result<ServerProfile, String> {
    mihomo_manager::save_profile_to_disk(&profile)?;

    // Immediately harden browser WebRTC + sync OS timezone to match ISP geolocation (fallback: America/Los_Angeles)
    if safe_mode::assert_mutations_allowed().is_ok() {
        let runtime_dir = mihomo_manager::get_runtime_dir();
        let isp_host = profile
            .active_isp()
            .map(|i| i.server.clone())
            .unwrap_or_default();
        if let Ok(env_st) =
            env_guard::apply_for_isp(&runtime_dir, &isp_host, profile.local_vpn.as_ref()).await
        {
            if let Ok(mut msg) = state.last_message.lock() {
                *msg = env_st.detail;
            }
        }
    }

    Ok(profile)
}

#[tauri::command]
async fn update_isp_landing(
    isp_landing: Option<IspLandingConfig>,
    state: State<'_, AppRuntimeState>,
) -> Result<ServerProfile, String> {
    let mut profile = mihomo_manager::load_saved_profile()?
        .ok_or_else(|| "尚未保存防泄漏配置，请先填写静态 ISP。".to_string())?;
    let mut isp = isp_landing
        .ok_or_else(|| "请保留有效的静态 ISP 作为落地出口。".to_string())?;
    isp.enabled = true;
    isp.server = isp.server.trim().to_string();
    if isp.server.is_empty() || isp.port == 0 {
        return Err("请填写有效的静态 ISP 地址与端口。".to_string());
    }

    if let Some(ref local_cfg) = profile.local_vpn {
        isp.protocol = local_vpn::auto_detect_isp_protocol(&isp, local_cfg).await;
    }

    profile.label = format!("静态 ISP 护盾 ({})", isp.server);
    profile.isp_landing = Some(isp);
    mihomo_manager::save_profile_to_disk(&profile)?;

    // Immediately harden browser WebRTC + sync OS timezone to match ISP geolocation (fallback: America/Los_Angeles)
    if safe_mode::assert_mutations_allowed().is_ok() {
        let runtime_dir = mihomo_manager::get_runtime_dir();
        let isp_host = profile
            .active_isp()
            .map(|i| i.server.clone())
            .unwrap_or_default();
        if let Ok(env_st) =
            env_guard::apply_for_isp(&runtime_dir, &isp_host, profile.local_vpn.as_ref()).await
        {
            if let Ok(mut msg) = state.last_message.lock() {
                *msg = env_st.detail;
            }
        }
    }

    Ok(profile)
}

#[tauri::command]
fn clear_profile(state: State<'_, AppRuntimeState>) -> Result<(), String> {
    {
        let mut child = state.mihomo_child.lock().map_err(|_| "状态锁异常")?;
        mihomo_manager::stop_mihomo_child(&mut child);
    }
    if safe_mode::assert_mutations_allowed().is_ok() {
        let runtime = mihomo_manager::get_runtime_dir();
        let _ = sysproxy::restore_system_proxy(&runtime, mihomo_manager::ISOLATED_MIXED_PORT);
    }
    mihomo_manager::delete_saved_profile()
}

#[tauri::command]
async fn probe_server_port(host: String, port: u16) -> PortProbeResult {
    health_checker::probe_tcp_port(&host, port).await
}

#[tauri::command]
fn preview_dry_run_bundle(profile: ServerProfile, mode: RoutingMode) -> DryRunBundle {
    templates::render_dry_run_bundle(&profile, &mode)
}

/// Instant (< 0.2ms) shield status query — zero subprocess spawning.
#[tauri::command]
fn get_shield_status(state: State<'_, AppRuntimeState>) -> ShieldStatus {
    let safety = get_environment_safety();
    let mihomo_running = state
        .mihomo_child
        .lock()
        .ok()
        .and_then(|mut guard| {
            if let Some(child) = guard.as_mut() {
                match child.try_wait() {
                    Ok(None) => Some(true),
                    _ => {
                        *guard = None;
                        Some(false)
                    }
                }
            } else {
                Some(false)
            }
        })
        .unwrap_or(false);

    let sysproxy_active = if safety.safe_mode {
        false
    } else {
        sysproxy::is_system_proxy_pointing_to_us(mihomo_manager::ISOLATED_MIXED_PORT)
    };

    let routing_mode = state
        .routing_mode
        .lock()
        .map(|g| g.clone())
        .unwrap_or(RoutingMode::Rule);

    let last_message = state
        .last_message
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    let saved_profile = mihomo_manager::load_saved_profile().ok().flatten();
    let local_vpn_target = saved_profile.as_ref().and_then(|p| {
        p.local_vpn.as_ref().map(|v| match v.kind {
            LocalVpnKind::LocalProxy => {
                if let Some(ref proc_name) = v.process_name {
                    format!("{proc_name} ({}:{})", v.host, v.port)
                } else {
                    format!("{}:{}", v.host, v.port)
                }
            }
            LocalVpnKind::TunPassthrough => "本机全局 VPN 网卡".to_string(),
            LocalVpnKind::Direct => "直连网络（无前置代理）".to_string(),
        })
    });
    let relay_mode = saved_profile
        .as_ref()
        .map(|p| p.relay_mode.clone())
        .unwrap_or(RelayMode::LocalVpn);
    let active_server_ip = saved_profile.as_ref().map(|p| p.server_ip.clone());
    let active_isp_ip = saved_profile
        .as_ref()
        .and_then(|p| p.active_isp().map(|isp| isp.server.clone()));
    let expected_egress_ip = saved_profile
        .as_ref()
        .map(|p| p.expected_claude_egress_ip());

    ShieldStatus {
        shield_active: mihomo_running && sysproxy_active,
        mihomo_running,
        sysproxy_active,
        relay_mode,
        local_vpn_target,
        routing_mode,
        safe_mode: safety.safe_mode,
        active_server_ip,
        active_isp_ip,
        expected_egress_ip,
        mixed_port: mihomo_manager::ISOLATED_MIXED_PORT,
        controller_port: mihomo_manager::ISOLATED_CONTROLLER_PORT,
        last_message,
    }
}

#[tauri::command]
fn set_routing_mode(
    mode: RoutingMode,
    state: State<'_, AppRuntimeState>,
) -> Result<ShieldStatus, String> {
    {
        let mut guard = state.routing_mode.lock().map_err(|_| "状态锁异常")?;
        *guard = mode.clone();
    }
    if let Ok(Some(mut profile)) = mihomo_manager::load_saved_profile() {
        profile.routing_mode = mode;
        let _ = mihomo_manager::save_profile_to_disk(&profile);
    }
    Ok(get_shield_status(state))
}

#[tauri::command]
async fn start_shield(state: State<'_, AppRuntimeState>) -> Result<ShieldStatus, String> {
    safe_mode::assert_mutations_allowed()?;

    let mut profile = mihomo_manager::load_saved_profile()?
        .ok_or_else(|| "尚未保存防泄漏配置，请先填写静态 ISP 信息。".to_string())?;

    let mode = state
        .routing_mode
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| profile.routing_mode.clone());
    let runtime_dir = mihomo_manager::get_runtime_dir();

    let isp = profile
        .active_isp()
        .cloned()
        .ok_or_else(|| "请先配置有效的静态 ISP 落地代理。".to_string())?;

    // Verify existing local proxy, re-discover local VPN, or gracefully use Direct mode
    let mut vpn_cfg = profile.local_vpn.clone();
    let verified_vpn = tokio::task::spawn_blocking(move || -> LocalVpnConfig {
        if let Some(ref mut vpn) = vpn_cfg {
            match vpn.kind {
                LocalVpnKind::LocalProxy => {
                    if let Some(proto) =
                        local_vpn::probe_local_proxy_protocol(vpn.host.trim(), vpn.port)
                    {
                        vpn.protocol = proto;
                        return vpn.clone();
                    }
                }
                LocalVpnKind::TunPassthrough | LocalVpnKind::Direct => {
                    return vpn.clone();
                }
            }
        }
        let fresh = local_vpn::detect_local_vpn(&runtime_dir);
        if fresh.detected {
            LocalVpnConfig {
                kind: fresh.kind,
                protocol: fresh.protocol,
                host: fresh.host,
                port: fresh.port,
                process_name: fresh.process_name,
                label: Some(fresh.detail),
            }
        } else {
            LocalVpnConfig {
                kind: LocalVpnKind::Direct,
                protocol: IspProtocol::Http,
                host: "direct".to_string(),
                port: 0,
                process_name: None,
                label: Some("直连网络（无前置代理）".to_string()),
            }
        }
    })
    .await
    .map_err(|e| format!("校验本机网络通道异常: {e}"))?;

    let (relay_mode, relay_target) = match verified_vpn.kind {
        LocalVpnKind::LocalProxy => (
            RelayMode::LocalVpn,
            format!("{}:{}", verified_vpn.host, verified_vpn.port),
        ),
        LocalVpnKind::TunPassthrough => (RelayMode::LocalVpn, "local-tun-vpn".to_string()),
        LocalVpnKind::Direct => (RelayMode::Direct, "direct-network".to_string()),
    };
    profile.relay_mode = relay_mode;
    profile.server_ip = relay_target;
    profile.local_vpn = Some(verified_vpn.clone());

    // Ensure protocol is auto-detected if not explicit
    if let Some(ref mut saved_isp) = profile.isp_landing {
        if !saved_isp.explicit_protocol {
            saved_isp.protocol =
                local_vpn::auto_detect_isp_protocol(saved_isp, &verified_vpn).await;
        }
    }
    let _ = mihomo_manager::save_profile_to_disk(&profile);

    let (config_path, _secret) = mihomo_manager::write_runtime_config(&profile, &mode)?;

    // Stop any existing child before spawning new one
    {
        let mut child_guard = state.mihomo_child.lock().map_err(|_| "状态锁异常")?;
        mihomo_manager::stop_mihomo_child(&mut child_guard);
    }

    let spawned_child = tokio::task::spawn_blocking(move || mihomo_manager::spawn_mihomo(&config_path))
        .await
        .map_err(|e| format!("启动内核任务失败: {e}"))??;

    {
        let mut child_guard = state.mihomo_child.lock().map_err(|_| "状态锁异常")?;
        *child_guard = Some(spawned_child);
    }

    let runtime_for_sys = mihomo_manager::get_runtime_dir();
    let sys_msg = match sysproxy::enable_system_proxy(
        &runtime_for_sys,
        mihomo_manager::ISOLATED_MIXED_PORT,
    ) {
        Ok(m) => m,
        Err(e) => {
            if let Ok(mut child_guard) = state.mihomo_child.lock() {
                mihomo_manager::stop_mihomo_child(&mut child_guard);
            }
            return Err(format!("接管系统代理失败：{e}"));
        }
    };

    let proto_str = profile
        .active_isp()
        .map(|i| i.protocol.as_mihomo_type().to_uppercase())
        .unwrap_or_else(|| "AUTO".to_string());

    if let Ok(mut msg) = state.last_message.lock() {
        *msg = format!(
            "防泄漏护盾已开启（静态 ISP {} · {}）· {}",
            isp.server, proto_str, sys_msg
        );
    }

    Ok(get_shield_status(state))
}

#[tauri::command]
fn stop_shield(state: State<'_, AppRuntimeState>) -> Result<ShieldStatus, String> {
    {
        let mut child_guard = state.mihomo_child.lock().map_err(|_| "状态锁异常")?;
        mihomo_manager::stop_mihomo_child(&mut child_guard);
    }

    let runtime_dir = mihomo_manager::get_runtime_dir();
    let msg_text = if safe_mode::assert_mutations_allowed().is_ok() {
        let sys_res =
            sysproxy::restore_system_proxy(&runtime_dir, mihomo_manager::ISOLATED_MIXED_PORT)
                .unwrap_or_else(|e| format!("系统代理恢复提示：{e}"));
        format!("护盾已关闭 · {sys_res}")
    } else {
        "只读保护模式：未改动宿主机系统网络。".to_string()
    };

    if let Ok(mut msg) = state.last_message.lock() {
        *msg = msg_text;
    }

    Ok(get_shield_status(state))
}

#[tauri::command]
fn emergency_restore_network(state: State<'_, AppRuntimeState>) -> Result<ShieldStatus, String> {
    {
        let mut child_guard = state.mihomo_child.lock().map_err(|_| "状态锁异常")?;
        mihomo_manager::stop_mihomo_child(&mut child_guard);
    }

    let runtime_dir = mihomo_manager::get_runtime_dir();
    let msg_text = if safe_mode::assert_mutations_allowed().is_ok() {
        let sys_res =
            sysproxy::restore_system_proxy(&runtime_dir, mihomo_manager::ISOLATED_MIXED_PORT)
                .unwrap_or_else(|e| format!("系统代理恢复提示：{e}"));
        let env_res = env_guard::restore_env_guard(&runtime_dir)
            .map(|st| st.detail)
            .unwrap_or_else(|e| format!("环境还原提示：{e}"));
        format!("已执行全面恢复 · {sys_res} · {env_res}")
    } else {
        "只读保护模式：未改动宿主机系统网络与环境设置。".to_string()
    };

    if let Ok(mut msg) = state.last_message.lock() {
        *msg = msg_text;
    }

    Ok(get_shield_status(state))
}

#[tauri::command]
fn get_env_guard_status() -> EnvGuardStatus {
    env_guard::get_env_guard_status(&mihomo_manager::get_runtime_dir())
}

#[tauri::command]
async fn apply_env_guard_now(
    state: State<'_, AppRuntimeState>,
) -> Result<EnvGuardStatus, String> {
    let profile = mihomo_manager::load_saved_profile()?
        .ok_or_else(|| "请先保存静态 ISP 配置后再同步环境。".to_string())?;
    let isp_host = profile
        .active_isp()
        .map(|i| i.server.clone())
        .unwrap_or_default();
    let runtime_dir = mihomo_manager::get_runtime_dir();
    let status = env_guard::apply_for_isp(&runtime_dir, &isp_host, profile.local_vpn.as_ref()).await?;
    if let Ok(mut msg) = state.last_message.lock() {
        *msg = status.detail.clone();
    }
    Ok(status)
}

#[tauri::command]
fn restore_env_guard(state: State<'_, AppRuntimeState>) -> Result<EnvGuardStatus, String> {
    let status = env_guard::restore_env_guard(&mihomo_manager::get_runtime_dir())?;
    if let Ok(mut msg) = state.last_message.lock() {
        *msg = status.detail.clone();
    }
    Ok(status)
}

#[tauri::command]
async fn run_health_check(
    state: State<'_, AppRuntimeState>,
) -> Result<HealthCheckReport, String> {
    let status = get_shield_status(state);
    let isp_chained = status.active_isp_ip.is_some();
    let local_proxy_port = if status.mihomo_running {
        Some(status.mixed_port)
    } else {
        None
    };

    health_checker::run_native_health_check(
        status.expected_egress_ip,
        status.active_server_ip,
        isp_chained,
        status.sysproxy_active,
        local_proxy_port,
        status.safe_mode,
    )
    .await
}

#[tauri::command]
fn open_claude_ip_check_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(CLAUDE_CHECK_WINDOW_LABEL) {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let url: url::Url = CLAUDE_CHECK_URL
        .parse()
        .map_err(|e| format!("体检网址解析失败: {e}"))?;

    WebviewWindowBuilder::new(&app, CLAUDE_CHECK_WINDOW_LABEL, WebviewUrl::External(url))
        .title("claude-sk 标准体检 — ip.net.coffee/claude")
        .inner_size(1100.0, 780.0)
        .center()
        .build()
        .map_err(|e| format!("打开内嵌体检窗口失败: {e}"))?;

    Ok(())
}

#[tauri::command]
fn reload_claude_ip_check_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(CLAUDE_CHECK_WINDOW_LABEL) {
        let url: url::Url = CLAUDE_CHECK_URL
            .parse()
            .map_err(|e| format!("体检网址解析失败: {e}"))?;
        existing
            .navigate(url)
            .map_err(|e| format!("刷新体检窗口失败: {e}"))?;
        let _ = existing.set_focus();
        Ok(())
    } else {
        open_claude_ip_check_window(app)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        show_main_window(app);
    }));

    builder
        .plugin(tauri_plugin_opener::init())
        .manage(AppRuntimeState::default())
        .setup(|app| {
            let show_item =
                MenuItem::with_id(app, "show", "打开 claude-sk", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(
                app,
                "quit",
                "退出 claude-sk（自动还原网络）",
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("claude-sk-tray")
                .tooltip("claude-sk · 静态 ISP 防泄漏护盾（后台运行中）")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => {
                        let state = app.state::<AppRuntimeState>();
                        state.is_quitting.store(true, Ordering::SeqCst);
                        cleanup_runtime(app);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _tray = tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<AppRuntimeState>();
                    if !state.is_quitting.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_environment_safety,
            detect_local_vpn,
            setup_local_vpn_isp,
            load_profile,
            save_profile,
            update_isp_landing,
            clear_profile,
            probe_server_port,
            preview_dry_run_bundle,
            get_shield_status,
            set_routing_mode,
            start_shield,
            stop_shield,
            emergency_restore_network,
            get_env_guard_status,
            apply_env_guard_now,
            restore_env_guard,
            run_health_check,
            open_claude_ip_check_window,
            reload_claude_ip_check_window,
        ])
        .build(tauri::generate_context!())
        .expect("error while building claude-sk application")
        .run(|app_handle, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } => {
                if !has_visible_windows {
                    show_main_window(app_handle);
                }
            }
            tauri::RunEvent::ExitRequested { .. } => {
                let state = app_handle.state::<AppRuntimeState>();
                state.is_quitting.store(true, Ordering::SeqCst);
                cleanup_runtime(app_handle);
            }
            tauri::RunEvent::Exit => {
                cleanup_runtime(app_handle);
            }
            _ => {}
        });
}
