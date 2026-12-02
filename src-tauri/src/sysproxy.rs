use std::fs;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::safe_mode;

#[cfg(target_os = "windows")]
use std::ffi::c_void;
#[cfg(target_os = "windows")]
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
const INTERNET_SETTINGS_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

#[cfg(target_os = "windows")]
#[link(name = "wininet")]
extern "system" {
    fn InternetSetOptionW(
        h_internet: *mut c_void,
        dw_option: u32,
        lp_buffer: *mut c_void,
        dw_buffer_length: u32,
    ) -> i32;
}

#[cfg(target_os = "windows")]
fn notify_wininet_proxy_changed() {
    const INTERNET_OPTION_REFRESH: u32 = 37;
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;
    unsafe {
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        let _ = InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSystemProxy {
    pub proxy_enable: u32,
    pub proxy_server: String,
    pub proxy_override: String,
}

pub fn backup_file_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("prev_sysproxy.json")
}

pub fn load_saved_backup(runtime_dir: &Path) -> Option<SavedSystemProxy> {
    let raw = fs::read_to_string(backup_file_path(runtime_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

// ============================================================================
// Windows implementation (Win32 Registry + WinINet)
// ============================================================================

/// Instant (< 0.1ms) pure-Win32 registry read — zero PowerShell subprocess overhead.
#[cfg(target_os = "windows")]
pub fn read_current_system_proxy() -> Option<SavedSystemProxy> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(INTERNET_SETTINGS_PATH, KEY_READ)
        .ok()?;
    let proxy_enable: u32 = key.get_value("ProxyEnable").unwrap_or(0);
    let proxy_server: String = key.get_value("ProxyServer").unwrap_or_default();
    let proxy_override: String = key.get_value("ProxyOverride").unwrap_or_default();
    Some(SavedSystemProxy {
        proxy_enable,
        proxy_server,
        proxy_override,
    })
}

#[cfg(target_os = "windows")]
fn apply_windows_proxy(enable: u32, server: &str, override_list: &str) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(INTERNET_SETTINGS_PATH, KEY_WRITE)
        .map_err(|e| format!("打开系统代理注册表项失败: {e}"))?;

    key.set_value("ProxyEnable", &enable)
        .map_err(|e| format!("写入 ProxyEnable 失败: {e}"))?;
    if !server.is_empty() {
        key.set_value("ProxyServer", &server)
            .map_err(|e| format!("写入 ProxyServer 失败: {e}"))?;
    }
    if !override_list.is_empty() {
        key.set_value("ProxyOverride", &override_list)
            .map_err(|e| format!("写入 ProxyOverride 失败: {e}"))?;
    }

    notify_wininet_proxy_changed();
    Ok(())
}

// ============================================================================
// macOS implementation (scutil + networksetup)
// ============================================================================

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MacProxyEntry {
    enabled: bool,
    server: String,
    port: u16,
}

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct MacServiceProxyBackup {
    service: String,
    web: MacProxyEntry,
    secure_web: MacProxyEntry,
    socks: MacProxyEntry,
    bypass_domains: Vec<String>,
}

#[cfg(target_os = "macos")]
fn macos_backup_file_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("prev_sysproxy_macos.json")
}

#[cfg(target_os = "macos")]
fn parse_scutil_proxy_output(text: &str) -> SavedSystemProxy {
    let mut http_en = false;
    let mut http_host = String::new();
    let mut http_port: u16 = 0;

    let mut https_en = false;
    let mut https_host = String::new();
    let mut https_port: u16 = 0;

    let mut socks_en = false;
    let mut socks_host = String::new();
    let mut socks_port: u16 = 0;

    let mut exceptions: Vec<String> = Vec::new();
    let mut in_exceptions = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if in_exceptions {
            if line == "}" {
                in_exceptions = false;
                continue;
            }
            if let Some((_, rhs)) = line.split_once(':') {
                let item = rhs.trim();
                if !item.is_empty() {
                    exceptions.push(item.to_string());
                }
            }
            continue;
        }

        if line.starts_with("ExceptionsList") && line.contains('<') {
            in_exceptions = true;
            continue;
        }

        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "HTTPEnable" => http_en = val == "1",
            "HTTPProxy" => http_host = val.to_string(),
            "HTTPPort" => http_port = val.parse().unwrap_or(0),
            "HTTPSEnable" => https_en = val == "1",
            "HTTPSProxy" => https_host = val.to_string(),
            "HTTPSPort" => https_port = val.parse().unwrap_or(0),
            "SOCKSEnable" => socks_en = val == "1",
            "SOCKSProxy" => socks_host = val.to_string(),
            "SOCKSPort" => socks_port = val.parse().unwrap_or(0),
            _ => {}
        }
    }

    let chosen = if http_en && !http_host.is_empty() && http_port > 0 {
        Some((http_host, http_port))
    } else if https_en && !https_host.is_empty() && https_port > 0 {
        Some((https_host, https_port))
    } else if socks_en && !socks_host.is_empty() && socks_port > 0 {
        Some((socks_host, socks_port))
    } else {
        None
    };

    match chosen {
        Some((host, port)) => SavedSystemProxy {
            proxy_enable: 1,
            proxy_server: format!("{host}:{port}"),
            proxy_override: exceptions.join(";"),
        },
        None => SavedSystemProxy {
            proxy_enable: 0,
            proxy_server: String::new(),
            proxy_override: exceptions.join(";"),
        },
    }
}

#[cfg(target_os = "macos")]
pub fn read_current_system_proxy() -> Option<SavedSystemProxy> {
    let out = Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(parse_scutil_proxy_output(&text))
}

#[cfg(target_os = "macos")]
fn parse_networkserviceorder_output(text: &str) -> Vec<(String, String)> {
    let mut services = Vec::new();
    let mut pending_name: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with('(') {
            if let Some(idx) = line.find(')') {
                let prefix = &line[1..idx];
                // Enabled service header looks like "(2) Wi-Fi"; disabled is "(*) Name"
                if prefix.chars().all(|c| c.is_ascii_digit()) && !prefix.is_empty() {
                    let name = line[idx + 1..].trim();
                    if !name.is_empty() {
                        pending_name = Some(name.to_string());
                    }
                    continue;
                }
            }
            if let Some(name) = pending_name.take() {
                if let Some(dev_idx) = line.find("Device:") {
                    let rest = &line[dev_idx + "Device:".len()..];
                    let dev = rest.trim_end_matches(')').trim();
                    if !dev.is_empty() {
                        services.push((name, dev.to_string()));
                    }
                }
            }
        }
    }
    services
}

#[cfg(target_os = "macos")]
fn default_route_interface() -> Option<String> {
    let out = Command::new("/sbin/route")
        .args(["-n", "get", "default"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(iface) = trimmed.strip_prefix("interface:") {
            let clean = iface.trim();
            if !clean.is_empty() {
                return Some(clean.to_string());
            }
        }
    }
    None
}

#[cfg(target_os = "macos")]
fn is_mac_interface_active(dev: &str) -> bool {
    let Ok(out) = Command::new("/sbin/ifconfig").arg(dev).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.contains("status: active") && text.contains("inet ")
}

#[cfg(target_os = "macos")]
fn list_target_network_services() -> Vec<String> {
    let Ok(out) = Command::new("/usr/sbin/networksetup")
        .arg("-listnetworkserviceorder")
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let all = parse_networkserviceorder_output(&String::from_utf8_lossy(&out.stdout));
    let default_dev = default_route_interface();

    let mut targets: Vec<String> = Vec::new();

    // 1. Default route physical hardware service first
    if let Some(ref def) = default_dev {
        for (svc, dev) in &all {
            if dev == def && !targets.contains(svc) {
                targets.push(svc.clone());
            }
        }
    }

    // 2. Any active physical en* service with an IPv4 address (handles active Wi-Fi + Ethernet and TUN VPNs)
    for (svc, dev) in &all {
        if dev.starts_with("en") && is_mac_interface_active(dev) && !targets.contains(svc) {
            targets.push(svc.clone());
        }
    }

    // 3. Fallbacks: prefer Wi-Fi, else first enabled non-bridge hardware service
    if targets.is_empty() {
        if let Some((svc, _)) = all.iter().find(|(s, _)| s.eq_ignore_ascii_case("Wi-Fi")) {
            targets.push(svc.clone());
        } else if let Some((svc, _)) = all.iter().find(|(_, d)| !d.starts_with("bridge")) {
            targets.push(svc.clone());
        } else if let Some((svc, _)) = all.first() {
            targets.push(svc.clone());
        }
    }

    targets
}

#[cfg(target_os = "macos")]
fn parse_networksetup_proxy_entry(text: &str) -> MacProxyEntry {
    let mut enabled = false;
    let mut server = String::new();
    let mut port: u16 = 0;

    for raw_line in text.lines() {
        let Some((k, v)) = raw_line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Enabled" => enabled = val.eq_ignore_ascii_case("Yes"),
            "Server" => server = val.to_string(),
            "Port" => port = val.parse().unwrap_or(0),
            _ => {}
        }
    }
    MacProxyEntry {
        enabled,
        server,
        port,
    }
}

#[cfg(target_os = "macos")]
fn read_mac_service_proxy_entry(service: &str, flag: &str) -> MacProxyEntry {
    let Ok(out) = Command::new("/usr/sbin/networksetup")
        .args([flag, service])
        .output()
    else {
        return MacProxyEntry {
            enabled: false,
            server: String::new(),
            port: 0,
        };
    };
    parse_networksetup_proxy_entry(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(target_os = "macos")]
fn read_mac_service_bypass_domains(service: &str) -> Vec<String> {
    let Ok(out) = Command::new("/usr/sbin/networksetup")
        .args(["-getproxybypassdomains", service])
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut domains = Vec::new();
    for line in text.lines() {
        let item = line.trim();
        if item.is_empty() || item.starts_with("There aren't any") {
            continue;
        }
        domains.push(item.to_string());
    }
    domains
}

#[cfg(target_os = "macos")]
fn run_networksetup(args: &[&str]) -> Result<(), String> {
    let out = Command::new("/usr/sbin/networksetup")
        .args(args)
        .output()
        .map_err(|e| format!("调用 networksetup 失败: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(format!("networksetup 执行失败 ({}): {}", args.join(" "), msg));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn is_own_entry(entry: &MacProxyEntry, mixed_port: u16) -> bool {
    entry.port == mixed_port
        && (entry.server == "127.0.0.1" || entry.server.eq_ignore_ascii_case("localhost"))
}

#[cfg(target_os = "macos")]
fn restore_mac_proxy_entry(
    service: &str,
    set_flag: &str,
    state_flag: &str,
    entry: &MacProxyEntry,
    mixed_port: u16,
) -> Result<(), String> {
    if entry.enabled && !entry.server.is_empty() && entry.port > 0 && !is_own_entry(entry, mixed_port)
    {
        let port_str = entry.port.to_string();
        run_networksetup(&[set_flag, service, &entry.server, &port_str])?;
        run_networksetup(&[state_flag, service, "on"])?;
    } else {
        run_networksetup(&[state_flag, service, "off"])?;
    }
    Ok(())
}

// ============================================================================
// Non-Windows / Non-macOS fallback
// ============================================================================

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn read_current_system_proxy() -> Option<SavedSystemProxy> {
    None
}

// ============================================================================
// Public Cross-Platform API
// ============================================================================

pub fn is_system_proxy_pointing_to_us(mixed_port: u16) -> bool {
    let Some(cur) = read_current_system_proxy() else {
        return false;
    };
    if cur.proxy_enable == 0 {
        return false;
    }
    let needle = format!("127.0.0.1:{mixed_port}");
    cur.proxy_server.contains(&needle)
        || cur.proxy_server.contains(&format!("localhost:{mixed_port}"))
}

pub fn enable_system_proxy(runtime_dir: &Path, mixed_port: u16) -> Result<String, String> {
    safe_mode::assert_mutations_allowed()?;
    fs::create_dir_all(runtime_dir).map_err(|e| format!("创建运行时目录失败: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        if !is_system_proxy_pointing_to_us(mixed_port) {
            if let Some(current) = read_current_system_proxy() {
                let json = serde_json::to_string_pretty(&current)
                    .map_err(|e| format!("序列化系统代理备份失败: {e}"))?;
                fs::write(backup_file_path(runtime_dir), json)
                    .map_err(|e| format!("保存系统代理备份失败: {e}"))?;
            }
        }

        let target = format!("127.0.0.1:{mixed_port}");
        let bypass = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";
        apply_windows_proxy(1, &target, bypass)?;
        Ok(format!("系统代理已自动接管至 {target}"))
    }

    #[cfg(target_os = "macos")]
    {
        let services = list_target_network_services();
        if services.is_empty() {
            return Err("未找到活跃的 macOS 网络服务（请确认 Wi-Fi 或以太网已连接）".to_string());
        }

        if !is_system_proxy_pointing_to_us(mixed_port) {
            if let Some(current) = read_current_system_proxy() {
                let json = serde_json::to_string_pretty(&current)
                    .map_err(|e| format!("序列化系统代理备份失败: {e}"))?;
                fs::write(backup_file_path(runtime_dir), json)
                    .map_err(|e| format!("保存系统代理备份失败: {e}"))?;
            }

            let backups: Vec<MacServiceProxyBackup> = services
                .iter()
                .map(|svc| MacServiceProxyBackup {
                    service: svc.clone(),
                    web: read_mac_service_proxy_entry(svc, "-getwebproxy"),
                    secure_web: read_mac_service_proxy_entry(svc, "-getsecurewebproxy"),
                    socks: read_mac_service_proxy_entry(svc, "-getsocksfirewallproxy"),
                    bypass_domains: read_mac_service_bypass_domains(svc),
                })
                .collect();
            let mac_json = serde_json::to_string_pretty(&backups)
                .map_err(|e| format!("序列化 macOS 代理备份失败: {e}"))?;
            fs::write(macos_backup_file_path(runtime_dir), mac_json)
                .map_err(|e| format!("保存 macOS 代理备份失败: {e}"))?;
        }

        let port_str = mixed_port.to_string();
        for svc in &services {
            run_networksetup(&["-setwebproxy", svc, "127.0.0.1", &port_str])?;
            run_networksetup(&["-setsecurewebproxy", svc, "127.0.0.1", &port_str])?;
            run_networksetup(&["-setsocksfirewallproxy", svc, "127.0.0.1", &port_str])?;
            run_networksetup(&[
                "-setproxybypassdomains",
                svc,
                "127.0.0.1",
                "localhost",
                "*.local",
                "10.0.0.0/8",
                "172.16.0.0/12",
                "192.168.0.0/16",
                "169.254.0.0/16",
                "100.64.0.0/10",
                "*.ts.net",
            ])?;
        }

        Ok(format!(
            "系统代理已自动接管（{} → 127.0.0.1:{mixed_port}）",
            services.join(" / ")
        ))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (runtime_dir, mixed_port);
        Err("当前系统暂不支持自动接管系统代理。".to_string())
    }
}

pub fn restore_system_proxy(runtime_dir: &Path, mixed_port: u16) -> Result<String, String> {
    safe_mode::assert_mutations_allowed()?;

    #[cfg(target_os = "windows")]
    {
        let backup_path = backup_file_path(runtime_dir);
        if let Some(saved) = load_saved_backup(runtime_dir) {
            let our_target = format!("127.0.0.1:{mixed_port}");
            let safe_enable = if saved.proxy_server.contains(&our_target) {
                0
            } else {
                saved.proxy_enable
            };
            let safe_server = if saved.proxy_server.contains(&our_target) {
                String::new()
            } else {
                saved.proxy_server.clone()
            };
            apply_windows_proxy(safe_enable, &safe_server, &saved.proxy_override)?;
            let _ = fs::remove_file(&backup_path);
            if safe_enable == 1 && !safe_server.is_empty() {
                return Ok(format!("已还原原有系统代理 ({safe_server})"));
            }
            return Ok("已还原系统代理设置".to_string());
        }

        if is_system_proxy_pointing_to_us(mixed_port) {
            apply_windows_proxy(0, "", "")?;
            return Ok(format!("已清理本机代理 ({mixed_port})"));
        }

        Ok("系统代理已就绪".to_string())
    }

    #[cfg(target_os = "macos")]
    {
        let mac_backup_path = macos_backup_file_path(runtime_dir);
        let generic_backup_path = backup_file_path(runtime_dir);

        if let Ok(raw) = fs::read_to_string(&mac_backup_path) {
            if let Ok(backups) = serde_json::from_str::<Vec<MacServiceProxyBackup>>(&raw) {
                let mut restored_names = Vec::new();
                for item in &backups {
                    restore_mac_proxy_entry(
                        &item.service,
                        "-setwebproxy",
                        "-setwebproxystate",
                        &item.web,
                        mixed_port,
                    )?;
                    restore_mac_proxy_entry(
                        &item.service,
                        "-setsecurewebproxy",
                        "-setsecurewebproxystate",
                        &item.secure_web,
                        mixed_port,
                    )?;
                    restore_mac_proxy_entry(
                        &item.service,
                        "-setsocksfirewallproxy",
                        "-setsocksfirewallproxystate",
                        &item.socks,
                        mixed_port,
                    )?;
                    if item.bypass_domains.is_empty() {
                        let _ =
                            run_networksetup(&["-setproxybypassdomains", &item.service, "Empty"]);
                    } else {
                        let mut args: Vec<&str> = vec!["-setproxybypassdomains", &item.service];
                        for d in &item.bypass_domains {
                            args.push(d.as_str());
                        }
                        let _ = run_networksetup(&args);
                    }
                    restored_names.push(item.service.clone());
                }
                let _ = fs::remove_file(&mac_backup_path);
                let _ = fs::remove_file(&generic_backup_path);
                return Ok(format!(
                    "已无痕还原 macOS 原有网络代理（{}）",
                    restored_names.join(" / ")
                ));
            }
        }

        if is_system_proxy_pointing_to_us(mixed_port) {
            let services = list_target_network_services();
            for svc in &services {
                let _ = run_networksetup(&["-setwebproxystate", svc, "off"]);
                let _ = run_networksetup(&["-setsecurewebproxystate", svc, "off"]);
                let _ = run_networksetup(&["-setsocksfirewallproxystate", svc, "off"]);
            }
            let _ = fs::remove_file(&generic_backup_path);
            return Ok(format!("已清理本机代理 ({mixed_port})"));
        }

        Ok("系统代理已就绪".to_string())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (runtime_dir, mixed_port);
        Ok("当前系统无需还原代理。".to_string())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn parses_scutil_proxy_enabled() {
        let sample = r#"<dictionary> {
  ExceptionsList : <array> {
    0 : 127.0.0.1
    1 : localhost
  }
  HTTPEnable : 1
  HTTPPort : 7897
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 1
  HTTPSPort : 7897
  HTTPSProxy : 127.0.0.1
  SOCKSEnable : 1
  SOCKSPort : 7897
  SOCKSProxy : 127.0.0.1
}"#;
        let parsed = parse_scutil_proxy_output(sample);
        assert_eq!(parsed.proxy_enable, 1);
        assert_eq!(parsed.proxy_server, "127.0.0.1:7897");
        assert_eq!(parsed.proxy_override, "127.0.0.1;localhost");
    }

    #[test]
    fn parses_networkserviceorder_skipping_disabled() {
        let sample = r#"An asterisk (*) denotes that a network service is disabled.
(1) Thunderbolt Bridge
(Hardware Port: Thunderbolt Bridge, Device: bridge0)

(*) Disabled Service
(Hardware Port: USB LAN, Device: en5)

(2) Wi-Fi
(Hardware Port: Wi-Fi, Device: en0)
"#;
        let services = parse_networkserviceorder_output(sample);
        assert_eq!(
            services,
            vec![
                ("Thunderbolt Bridge".to_string(), "bridge0".to_string()),
                ("Wi-Fi".to_string(), "en0".to_string()),
            ]
        );
    }

    #[test]
    fn parses_networksetup_proxy_entry_output() {
        let sample = "Enabled: Yes\nServer: 127.0.0.1\nPort: 7890\nAuthenticated Proxy Enabled: 0\n";
        let entry = parse_networksetup_proxy_entry(sample);
        assert!(entry.enabled);
        assert_eq!(entry.server, "127.0.0.1");
        assert_eq!(entry.port, 7890);
    }
}
