use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::models::{EnvGuardStatus, LocalVpnConfig, LocalVpnKind};
use crate::safe_mode;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_FALLBACK_IANA_TZ: &str = "America/Los_Angeles";
pub const WEBRTC_POLICY_NAME: &str = "WebRtcIPHandlingPolicy";
pub const WEBRTC_SAFE_VALUE: &str = "disable_non_proxied_udp";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebRtcEntryBackup {
    pub browser: String,
    pub target: String,
    pub existed: bool,
    pub previous_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvGuardBackup {
    pub original_timezone: Option<String>,
    pub applied_iana_timezone: String,
    pub applied_windows_timezone: String,
    pub timezone_applied: bool,
    pub webrtc_entries: Vec<WebRtcEntryBackup>,
    pub applied_at: String,
}

pub fn backup_file_path(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("prev_env_guard.json")
}

pub fn load_backup(runtime_dir: &Path) -> Option<EnvGuardBackup> {
    let raw = fs::read_to_string(backup_file_path(runtime_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn is_valid_iana_tz(tz: &str) -> bool {
    let t = tz.trim();
    if t.is_empty() || t.len() > 64 || !t.contains('/') || t.contains("..") {
        return false;
    }
    if t.starts_with('/') || t.ends_with('/') {
        return false;
    }
    t.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'+'))
}

pub fn iana_to_windows_tz(iana: &str) -> &'static str {
    match iana.trim() {
        // United States & Canada
        "America/Los_Angeles" | "America/Vancouver" | "America/Tijuana" | "US/Pacific" => {
            "Pacific Standard Time"
        }
        "America/New_York"
        | "America/Toronto"
        | "America/Detroit"
        | "America/Montreal"
        | "America/Indiana/Indianapolis"
        | "America/Kentucky/Louisville"
        | "US/Eastern" => "Eastern Standard Time",
        "America/Chicago"
        | "America/Winnipeg"
        | "America/Indiana/Knox"
        | "America/Menominee"
        | "US/Central" => "Central Standard Time",
        "America/Denver" | "America/Edmonton" | "America/Boise" | "US/Mountain" => {
            "Mountain Standard Time"
        }
        "America/Phoenix" | "US/Arizona" => "US Mountain Standard Time",
        "America/Anchorage" | "America/Juneau" | "US/Alaska" => "Alaskan Standard Time",
        "Pacific/Honolulu" | "US/Hawaii" => "Hawaiian Standard Time",
        "America/Halifax" => "Atlantic Standard Time",
        "America/Mexico_City" => "Central Standard Time (Mexico)",
        "America/Sao_Paulo" => "E. South America Standard Time",
        "America/Argentina/Buenos_Aires" => "Argentina Standard Time",

        // Europe
        "Europe/London" | "Europe/Dublin" | "Europe/Lisbon" => "GMT Standard Time",
        "Europe/Berlin"
        | "Europe/Amsterdam"
        | "Europe/Rome"
        | "Europe/Stockholm"
        | "Europe/Vienna"
        | "Europe/Zurich"
        | "Europe/Oslo"
        | "Europe/Copenhagen" => "W. Europe Standard Time",
        "Europe/Paris" | "Europe/Madrid" | "Europe/Brussels" => "Romance Standard Time",
        "Europe/Warsaw" | "Europe/Prague" | "Europe/Budapest" => "Central European Standard Time",
        "Europe/Helsinki" | "Europe/Riga" | "Europe/Tallinn" | "Europe/Vilnius"
        | "Europe/Sofia" => "FLE Standard Time",
        "Europe/Athens" | "Europe/Bucharest" => "GTB Standard Time",
        "Europe/Istanbul" => "Turkey Standard Time",
        "Europe/Moscow" => "Russian Standard Time",

        // Asia-Pacific & Middle East
        "Asia/Tokyo" => "Tokyo Standard Time",
        "Asia/Seoul" => "Korea Standard Time",
        "Asia/Singapore" | "Asia/Kuala_Lumpur" => "Singapore Standard Time",
        "Asia/Taipei" => "Taipei Standard Time",
        "Asia/Hong_Kong" | "Asia/Shanghai" | "Asia/Chongqing" | "Asia/Macau" => {
            "China Standard Time"
        }
        "Asia/Bangkok" | "Asia/Ho_Chi_Minh" | "Asia/Jakarta" => "SE Asia Standard Time",
        "Asia/Manila" => "Singapore Standard Time",
        "Asia/Kolkata" | "Asia/Calcutta" => "India Standard Time",
        "Asia/Dubai" => "Arabian Standard Time",
        "Asia/Jerusalem" => "Israel Standard Time",
        "Australia/Sydney" | "Australia/Melbourne" | "Australia/Brisbane" => {
            "AUS Eastern Standard Time"
        }
        "Australia/Perth" => "W. Australia Standard Time",
        "Pacific/Auckland" => "New Zealand Standard Time",

        // Safe default matching US West Coast
        _ => "Pacific Standard Time",
    }
}

fn is_public_ipv4(host: &str) -> bool {
    let Ok(ip) = host.trim().parse::<Ipv4Addr>() else {
        return false;
    };
    let o = ip.octets();
    if ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified() {
        return false;
    }
    // Exclude RFC 5737 documentation ranges
    if (o[0] == 192 && o[1] == 0 && o[2] == 2)
        || (o[0] == 198 && o[1] == 51 && o[2] == 100)
        || (o[0] == 203 && o[1] == 0 && o[2] == 113)
    {
        return false;
    }
    true
}

fn build_geo_client(local_vpn: Option<&LocalVpnConfig>) -> Client {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent(concat!("claude-sk/", env!("CARGO_PKG_VERSION")));
    if let Some(vpn) = local_vpn {
        if vpn.kind == LocalVpnKind::LocalProxy && vpn.port > 0 {
            let scheme = match vpn.protocol {
                crate::models::IspProtocol::Socks5 => "socks5h",
                crate::models::IspProtocol::Http => "http",
            };
            let proxy_url = format!("{scheme}://{}:{}", vpn.host.trim(), vpn.port);
            if let Ok(p) = reqwest::Proxy::all(&proxy_url) {
                builder = builder.proxy(p);
            }
        }
    }
    builder.build().unwrap_or_else(|_| Client::new())
}

async fn query_iana_timezone_with_client(client: &Client, ip: &str) -> Option<String> {
    // Primary: ipwho.is (HTTPS, clean JSON)
    if let Ok(resp) = client.get(format!("https://ipwho.is/{ip}")).send().await {
        if let Ok(v) = resp.json::<serde_json::Value>().await {
            if v.get("success").and_then(|s| s.as_bool()) == Some(true) {
                if let Some(tz) = v
                    .get("timezone")
                    .and_then(|t| t.get("id"))
                    .and_then(|id| id.as_str())
                {
                    if is_valid_iana_tz(tz) {
                        return Some(tz.to_string());
                    }
                }
            }
        }
    }

    // Secondary: ip-api.com
    if let Ok(resp) = client
        .get(format!("http://ip-api.com/json/{ip}?fields=status,timezone"))
        .send()
        .await
    {
        if let Ok(v) = resp.json::<serde_json::Value>().await {
            if v.get("status").and_then(|s| s.as_str()) == Some("success") {
                if let Some(tz) = v.get("timezone").and_then(|t| t.as_str()) {
                    if is_valid_iana_tz(tz) {
                        return Some(tz.to_string());
                    }
                }
            }
        }
    }

    None
}

/// Resolves the ISP server's real GeoIP IANA timezone (e.g. "America/New_York"),
/// falling back cleanly to America/Los_Angeles if lookup is unavailable.
pub async fn resolve_isp_iana_timezone(
    isp_server: &str,
    local_vpn: Option<&LocalVpnConfig>,
) -> String {
    let trimmed = isp_server.trim();
    if !is_public_ipv4(trimmed) {
        return DEFAULT_FALLBACK_IANA_TZ.to_string();
    }

    // Try via local VPN proxy first (fast & reliable inside China), then direct fallback
    if local_vpn.is_some() {
        let proxied = build_geo_client(local_vpn);
        if let Some(tz) = query_iana_timezone_with_client(&proxied, trimmed).await {
            return tz;
        }
    }

    let direct = build_geo_client(None);
    if let Some(tz) = query_iana_timezone_with_client(&direct, trimmed).await {
        return tz;
    }

    DEFAULT_FALLBACK_IANA_TZ.to_string()
}

// ============================================================================
// Platform Timezone Read / Set
// ============================================================================

#[cfg(target_os = "windows")]
pub fn read_current_system_timezone() -> String {
    let mut cmd = Command::new("tzutil");
    cmd.arg("/g").creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "Unknown".to_string(),
    }
}

#[cfg(target_os = "macos")]
pub fn read_current_system_timezone() -> String {
    if let Ok(link) = fs::read_link("/etc/localtime") {
        let s = link.to_string_lossy();
        for prefix in ["/var/db/timezone/zoneinfo/", "/usr/share/zoneinfo/"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                if is_valid_iana_tz(rest) {
                    return rest.to_string();
                }
            }
        }
    }
    "Unknown".to_string()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn read_current_system_timezone() -> String {
    "Unknown".to_string()
}

#[cfg(target_os = "windows")]
fn set_system_timezone(iana: &str, win_tz: &str) -> Result<String, String> {
    let _ = iana;
    let current = read_current_system_timezone();
    if current.eq_ignore_ascii_case(win_tz) {
        return Ok(format!("系统时区已与 ISP 一致 ({win_tz})"));
    }

    let mut cmd = Command::new("tzutil");
    cmd.args(["/s", win_tz]).creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .output()
        .map_err(|e| format!("调用 tzutil 失败: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !err.is_empty() { err } else { stdout };
        return Err(format!("切换 Windows 系统时区失败: {msg}"));
    }
    Ok(format!("系统时区已切换为 {win_tz}"))
}

#[cfg(target_os = "macos")]
fn resolve_valid_macos_iana(iana: &str) -> String {
    if is_valid_iana_tz(iana)
        && (Path::new(&format!("/var/db/timezone/zoneinfo/{iana}")).exists()
            || Path::new(&format!("/usr/share/zoneinfo/{iana}")).exists())
    {
        iana.to_string()
    } else {
        DEFAULT_FALLBACK_IANA_TZ.to_string()
    }
}

#[cfg(target_os = "macos")]
fn set_system_timezone(iana: &str, _win_tz: &str) -> Result<String, String> {
    let target = resolve_valid_macos_iana(iana);
    let current = read_current_system_timezone();
    if current == target {
        return Ok(format!("系统时区已与 ISP 一致 ({target})"));
    }

    // target is strictly validated by is_valid_iana_tz (alphanumeric + / _ - + only)
    let script = format!(
        "do shell script \"/usr/sbin/systemsetup -settimezone '{target}'\" with administrator privileges with prompt \"claude-sk 需要系统授权，将 macOS 时区同步为静态 ISP 归属地 ({target})\""
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("调用 macOS 授权窗口失败: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("用户取消了 macOS 时区切换授权".to_string());
        }
        return Err(format!("切换 macOS 时区失败: {stderr}"));
    }

    Ok(format!("系统时区已切换为 {target}"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn set_system_timezone(_iana: &str, _win_tz: &str) -> Result<String, String> {
    Err("当前系统暂不支持自动切换系统时区".to_string())
}

#[cfg(target_os = "windows")]
fn restore_raw_system_timezone(original_tz: &str) -> Result<String, String> {
    if original_tz.trim().is_empty() || original_tz == "Unknown" {
        return Ok("无需还原系统时区".to_string());
    }
    set_system_timezone("", original_tz.trim())
}

#[cfg(target_os = "macos")]
fn restore_raw_system_timezone(original_tz: &str) -> Result<String, String> {
    let target = original_tz.trim();
    if !is_valid_iana_tz(target) {
        return Ok("无需还原系统时区".to_string());
    }
    let current = read_current_system_timezone();
    if current == target {
        return Ok(format!("系统时区已是原时区 ({target})"));
    }

    let script = format!(
        "do shell script \"/usr/sbin/systemsetup -settimezone '{target}'\" with administrator privileges with prompt \"claude-sk 需要系统授权，将 macOS 时区还原为原时区 ({target})\""
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("调用 macOS 授权窗口失败: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("还原 macOS 时区失败: {stderr}"));
    }
    Ok(format!("已还原原有系统时区 ({target})"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn restore_raw_system_timezone(_original_tz: &str) -> Result<String, String> {
    Ok("无需还原系统时区".to_string())
}

// ============================================================================
// Platform WebRTC Policy Read / Apply / Restore
// ============================================================================

#[cfg(target_os = "windows")]
const WINDOWS_BROWSER_POLICIES: &[(&str, &str)] = &[
    ("Chrome", r"Software\Policies\Google\Chrome"),
    ("Edge", r"Software\Policies\Microsoft\Edge"),
    ("Brave", r"Software\Policies\BraveSoftware\Brave-Browser"),
];

#[cfg(target_os = "windows")]
fn read_webrtc_protected_browsers() -> Vec<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut protected = Vec::new();
    for (browser, path) in WINDOWS_BROWSER_POLICIES {
        if let Ok(key) = hkcu.open_subkey_with_flags(path, KEY_READ) {
            if let Ok(val) = key.get_value::<String, _>(WEBRTC_POLICY_NAME) {
                if val.eq_ignore_ascii_case(WEBRTC_SAFE_VALUE) {
                    protected.push((*browser).to_string());
                }
            }
        }
    }
    protected
}

#[cfg(target_os = "windows")]
fn apply_webrtc_policies(existing_backup: Option<&[WebRtcEntryBackup]>) -> Result<Vec<WebRtcEntryBackup>, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut entries = Vec::new();

    for (browser, path) in WINDOWS_BROWSER_POLICIES {
        let prior = existing_backup
            .and_then(|list| list.iter().find(|e| e.target == *path))
            .cloned();

        let entry = if let Some(prev) = prior {
            prev
        } else {
            let existing_val = hkcu
                .open_subkey_with_flags(path, KEY_READ)
                .ok()
                .and_then(|k| k.get_value::<String, _>(WEBRTC_POLICY_NAME).ok());
            WebRtcEntryBackup {
                browser: (*browser).to_string(),
                target: (*path).to_string(),
                existed: existing_val.is_some(),
                previous_value: existing_val,
            }
        };

        let (key, _) = hkcu
            .create_subkey(path)
            .map_err(|e| format!("创建 {browser} WebRTC 策略项失败: {e}"))?;
        key.set_value(WEBRTC_POLICY_NAME, &WEBRTC_SAFE_VALUE)
            .map_err(|e| format!("写入 {browser} WebRTC 策略失败: {e}"))?;
        entries.push(entry);
    }

    Ok(entries)
}

#[cfg(target_os = "windows")]
fn restore_webrtc_policies(entries: &[WebRtcEntryBackup]) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for entry in entries {
        if entry.existed {
            if let Some(ref prev) = entry.previous_value {
                if let Ok((key, _)) = hkcu.create_subkey(&entry.target) {
                    let _ = key.set_value(WEBRTC_POLICY_NAME, prev);
                }
            }
        } else if let Ok(key) = hkcu.open_subkey_with_flags(&entry.target, KEY_WRITE) {
            let _ = key.delete_value(WEBRTC_POLICY_NAME);
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
const MACOS_BROWSER_BUNDLES: &[(&str, &str, &str)] = &[
    ("Chrome", "com.google.Chrome", "/Applications/Google Chrome.app"),
    ("Edge", "com.microsoft.edgemac", "/Applications/Microsoft Edge.app"),
    ("Brave", "com.brave.Browser", "/Applications/Brave Browser.app"),
    ("Arc", "company.thebrowser.Browser", "/Applications/Arc.app"),
];

#[cfg(target_os = "macos")]
fn read_mac_default_string(bundle_id: &str, key: &str) -> Option<String> {
    let out = Command::new("/usr/bin/defaults")
        .args(["read", bundle_id, key])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if val.is_empty() { None } else { Some(val) }
}

#[cfg(target_os = "macos")]
fn read_webrtc_protected_browsers() -> Vec<String> {
    let mut protected = Vec::new();
    for (browser, bundle_id, _) in MACOS_BROWSER_BUNDLES {
        if let Some(val) = read_mac_default_string(bundle_id, WEBRTC_POLICY_NAME) {
            if val.eq_ignore_ascii_case(WEBRTC_SAFE_VALUE) {
                protected.push((*browser).to_string());
            }
        }
    }
    protected
}

#[cfg(target_os = "macos")]
fn apply_webrtc_policies(
    existing_backup: Option<&[WebRtcEntryBackup]>,
) -> Result<Vec<WebRtcEntryBackup>, String> {
    let mut entries = Vec::new();
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let prefs_dir = home.join("Library").join("Preferences");

    for (browser, bundle_id, app_path) in MACOS_BROWSER_BUNDLES {
        let installed_or_chrome = *bundle_id == "com.google.Chrome"
            || Path::new(app_path).exists()
            || prefs_dir.join(format!("{bundle_id}.plist")).exists();
        if !installed_or_chrome {
            continue;
        }

        let prior = existing_backup
            .and_then(|list| list.iter().find(|e| e.target == *bundle_id))
            .cloned();

        let entry = if let Some(prev) = prior {
            prev
        } else {
            let existing_val = read_mac_default_string(bundle_id, WEBRTC_POLICY_NAME);
            WebRtcEntryBackup {
                browser: (*browser).to_string(),
                target: (*bundle_id).to_string(),
                existed: existing_val.is_some(),
                previous_value: existing_val,
            }
        };

        let out = Command::new("/usr/bin/defaults")
            .args(["write", bundle_id, WEBRTC_POLICY_NAME, "-string", WEBRTC_SAFE_VALUE])
            .output()
            .map_err(|e| format!("写入 {browser} WebRTC 策略失败: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("写入 {browser} WebRTC 策略失败: {stderr}"));
        }
        entries.push(entry);
    }

    Ok(entries)
}

#[cfg(target_os = "macos")]
fn restore_webrtc_policies(entries: &[WebRtcEntryBackup]) -> Result<(), String> {
    for entry in entries {
        if entry.existed {
            if let Some(ref prev) = entry.previous_value {
                let _ = Command::new("/usr/bin/defaults")
                    .args(["write", &entry.target, WEBRTC_POLICY_NAME, "-string", prev])
                    .output();
            }
        } else {
            let _ = Command::new("/usr/bin/defaults")
                .args(["delete", &entry.target, WEBRTC_POLICY_NAME])
                .output();
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn read_webrtc_protected_browsers() -> Vec<String> {
    Vec::new()
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn apply_webrtc_policies(
    _existing_backup: Option<&[WebRtcEntryBackup]>,
) -> Result<Vec<WebRtcEntryBackup>, String> {
    Ok(Vec::new())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn restore_webrtc_policies(_entries: &[WebRtcEntryBackup]) -> Result<(), String> {
    Ok(())
}

// ============================================================================
// Public Cross-Platform API
// ============================================================================

pub fn get_env_guard_status(runtime_dir: &Path) -> EnvGuardStatus {
    let backup = load_backup(runtime_dir);
    let current_timezone = read_current_system_timezone();
    let webrtc_browsers = read_webrtc_protected_browsers();
    let webrtc_protected = !webrtc_browsers.is_empty();

    let (target_timezone, original_timezone, timezone_synced, has_backup) =
        if let Some(ref b) = backup {
            let expected = if cfg!(target_os = "windows") {
                b.applied_windows_timezone.as_str()
            } else {
                b.applied_iana_timezone.as_str()
            };
            let synced = current_timezone.eq_ignore_ascii_case(expected);
            (
                Some(b.applied_iana_timezone.clone()),
                b.original_timezone.clone(),
                synced,
                true,
            )
        } else {
            (None, None, false, false)
        };

    let detail = if webrtc_protected && timezone_synced {
        format!(
            "已加固浏览器 WebRTC（{}）并同步系统时区为 {}",
            webrtc_browsers.join(" / "),
            target_timezone.as_deref().unwrap_or(&current_timezone)
        )
    } else if webrtc_protected {
        format!(
            "已加固浏览器 WebRTC（{}）；当前系统时区为 {}",
            webrtc_browsers.join(" / "),
            current_timezone
        )
    } else {
        format!("尚未应用环境加固（当前系统时区：{current_timezone}）")
    };

    EnvGuardStatus {
        webrtc_protected,
        webrtc_browsers,
        current_timezone,
        target_timezone,
        original_timezone,
        timezone_synced,
        has_backup,
        detail,
    }
}

/// Automatically applies browser WebRTC leak protection and syncs OS timezone
/// to match the static ISP's real geolocation (fallback: America/Los_Angeles).
/// Strictly respects safe_mode::assert_mutations_allowed() so host anti-leak setups are never touched.
pub async fn apply_for_isp(
    runtime_dir: &Path,
    isp_server: &str,
    local_vpn: Option<&LocalVpnConfig>,
) -> Result<EnvGuardStatus, String> {
    safe_mode::assert_mutations_allowed()?;
    fs::create_dir_all(runtime_dir).map_err(|e| format!("创建运行时目录失败: {e}"))?;

    let target_iana = resolve_isp_iana_timezone(isp_server, local_vpn).await;
    let target_win = iana_to_windows_tz(&target_iana).to_string();

    let existing = load_backup(runtime_dir);
    let original_tz = existing
        .as_ref()
        .and_then(|b| b.original_timezone.clone())
        .or_else(|| {
            let cur = read_current_system_timezone();
            if cur == "Unknown" || cur.is_empty() {
                None
            } else {
                Some(cur)
            }
        });

    let webrtc_res = apply_webrtc_policies(existing.as_ref().map(|b| b.webrtc_entries.as_slice()));
    let webrtc_entries = match webrtc_res {
        Ok(list) => list,
        Err(e) => return Err(e),
    };

    let tz_res = set_system_timezone(&target_iana, &target_win);
    let (tz_ok, tz_note) = match tz_res {
        Ok(msg) => (true, msg),
        Err(err) => (false, err),
    };

    let backup = EnvGuardBackup {
        original_timezone: original_tz,
        applied_iana_timezone: target_iana.clone(),
        applied_windows_timezone: target_win.clone(),
        timezone_applied: tz_ok,
        webrtc_entries,
        applied_at: Utc::now().to_rfc3339(),
    };

    let json = serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("序列化环境加固备份失败: {e}"))?;
    fs::write(backup_file_path(runtime_dir), json)
        .map_err(|e| format!("保存环境加固备份失败: {e}"))?;

    let mut status = get_env_guard_status(runtime_dir);
    let browser_list = if status.webrtc_browsers.is_empty() {
        "Chrome / Edge".to_string()
    } else {
        status.webrtc_browsers.join(" / ")
    };

    status.detail = if tz_ok {
        format!(
            "已自动加固 WebRTC（{browser_list}）且{tz_note}（已打开的浏览器重启一次即生效）"
        )
    } else {
        format!(
            "已自动加固 WebRTC（{browser_list}）；时区未变更（{tz_note}，可稍后在护盾页点击「同步时区与 WebRTC」重试）"
        )
    };

    Ok(status)
}

/// Restores the user's original system timezone and browser WebRTC policies from backup.
pub fn restore_env_guard(runtime_dir: &Path) -> Result<EnvGuardStatus, String> {
    safe_mode::assert_mutations_allowed()?;

    let path = backup_file_path(runtime_dir);
    let Some(backup) = load_backup(runtime_dir) else {
        let mut st = get_env_guard_status(runtime_dir);
        st.detail = "未检测到环境修改记录，当前无需还原。".to_string();
        return Ok(st);
    };

    let _ = restore_webrtc_policies(&backup.webrtc_entries);

    let tz_note = if let Some(ref orig_tz) = backup.original_timezone {
        match restore_raw_system_timezone(orig_tz) {
            Ok(msg) => msg,
            Err(e) => e,
        }
    } else {
        "未记录原时区，跳过时区还原".to_string()
    };

    let _ = fs::remove_file(&path);

    let mut status = get_env_guard_status(runtime_dir);
    status.detail = format!("已还原浏览器 WebRTC 策略 · {tz_note}");
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_iana_timezone_safely() {
        assert!(is_valid_iana_tz("America/Los_Angeles"));
        assert!(is_valid_iana_tz("America/Indiana/Indianapolis"));
        assert!(is_valid_iana_tz("Asia/Shanghai"));
        assert!(is_valid_iana_tz("Etc/GMT+8"));
        assert!(!is_valid_iana_tz(""));
        assert!(!is_valid_iana_tz("America/Los_Angeles; rm -rf /"));
        assert!(!is_valid_iana_tz("../etc/passwd"));
        assert!(!is_valid_iana_tz("America/'Los_Angeles'"));
    }

    #[test]
    fn maps_iana_to_windows_tz_accurately() {
        assert_eq!(iana_to_windows_tz("America/Los_Angeles"), "Pacific Standard Time");
        assert_eq!(iana_to_windows_tz("America/New_York"), "Eastern Standard Time");
        assert_eq!(iana_to_windows_tz("America/Chicago"), "Central Standard Time");
        assert_eq!(iana_to_windows_tz("Europe/London"), "GMT Standard Time");
        assert_eq!(iana_to_windows_tz("Asia/Tokyo"), "Tokyo Standard Time");
        assert_eq!(iana_to_windows_tz("Unknown/Place"), "Pacific Standard Time");
    }

    #[test]
    fn excludes_private_and_doc_ips_from_geo_lookup() {
        assert!(!is_public_ipv4("127.0.0.1"));
        assert!(!is_public_ipv4("192.168.1.1"));
        assert!(!is_public_ipv4("198.51.100.42"));
        assert!(is_public_ipv4("8.8.8.8"));
    }

    #[test]
    fn respects_external_egress_anchor_on_apply() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        if safe_mode::has_external_egress_pf_anchor() {
            let res = rt.block_on(apply_for_isp(
                Path::new("/tmp/claude-sk-env-guard-test"),
                "198.51.100.42",
                None,
            ));
            assert!(
                res.is_err(),
                "Host with an external *.egress PF anchor MUST block env_guard mutations"
            );
        }
    }
}
