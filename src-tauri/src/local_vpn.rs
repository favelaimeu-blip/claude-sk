use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as AsyncTcpStream;
use tokio::time::timeout;

use crate::mihomo_manager;
use crate::models::{
    DetectedLocalVpn, IspLandingConfig, IspProtocol, LocalVpnConfig, LocalVpnKind,
};
use crate::sysproxy;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Common local proxy ports used by desktop VPN / proxy software.
/// Excludes claude-sk's own ports (17890, 19090, 15353).
const COMMON_VPN_PORTS: &[u16] = &[
    7890, 7892, 7897, 7891, 10808, 10809, 1080, 2080, 2081, 20171, 8889, 8080, 8888,
];

fn is_our_own_port(port: u16) -> bool {
    port == mihomo_manager::ISOLATED_MIXED_PORT
        || port == mihomo_manager::ISOLATED_CONTROLLER_PORT
        || port == 15353
        || port == 58159
}

fn parse_proxy_server_str(raw: &str) -> Option<(String, u16)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let candidates: Vec<&str> = if trimmed.contains(';') {
        trimmed.split(';').collect()
    } else {
        vec![trimmed]
    };

    for entry in candidates {
        let mut s = entry.trim();
        if let Some((_, rhs)) = s.split_once('=') {
            s = rhs.trim();
        }
        if let Some((_, rhs)) = s.split_once("://") {
            s = rhs.trim();
        }
        if let Some((host, port_str)) = s.rsplit_once(':') {
            let host_clean = host.trim();
            if let Ok(port) = port_str.trim().parse::<u16>() {
                if !host_clean.is_empty() && port > 0 {
                    let norm_host = if host_clean.eq_ignore_ascii_case("localhost") {
                        "127.0.0.1".to_string()
                    } else {
                        host_clean.to_string()
                    };
                    return Some((norm_host, port));
                }
            }
        }
    }
    None
}

/// Fast local port TCP + SOCKS5 handshake probe (< 5ms on loopback).
pub fn probe_local_proxy_protocol(host: &str, port: u16) -> Option<IspProtocol> {
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(120)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(150)));

    if stream.write_all(&[0x05, 0x01, 0x00]).is_ok() {
        let mut buf = [0u8; 2];
        if stream.read_exact(&mut buf).is_ok() && buf[0] == 0x05 && buf[1] == 0x00 {
            return Some(IspProtocol::Socks5);
        }
    }

    if TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok() {
        return Some(IspProtocol::Http);
    }
    None
}

/// Fast (< 35ms) process lookup using native netstat + tasklist instead of cold PowerShell.
#[cfg(target_os = "windows")]
fn find_process_name_for_port(port: u16) -> Option<String> {
    let mut cmd = Command::new("netstat");
    cmd.args(["-ano", "-p", "TCP"]);
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd.output().ok()?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let needle = format!(":{port}");
    let mut pid: Option<String> = None;

    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 5 && cols[3].eq_ignore_ascii_case("LISTENING") {
            let local = cols[1];
            if local.ends_with(&needle)
                && (local.starts_with("127.0.0.1:")
                    || local.starts_with("0.0.0.0:")
                    || local.starts_with("[::]:")
                    || local.starts_with("[::1]:"))
            {
                pid = Some(cols[4].to_string());
                break;
            }
        }
    }

    let pid_str = pid?;
    let mut tl = Command::new("tasklist");
    tl.args(["/FI", &format!("PID eq {pid_str}"), "/FO", "CSV", "/NH"]);
    tl.creation_flags(CREATE_NO_WINDOW);
    let tl_out = tl.output().ok()?;
    let line = String::from_utf8_lossy(&tl_out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    let raw_name = line.split(',').next()?.trim().trim_matches('"');
    if raw_name.is_empty() || raw_name.starts_with("INFO:") {
        return None;
    }
    Some(
        raw_name
            .strip_suffix(".exe")
            .or_else(|| raw_name.strip_suffix(".EXE"))
            .unwrap_or(raw_name)
            .to_string(),
    )
}

#[cfg(target_os = "macos")]
fn find_process_name_for_port(port: u16) -> Option<String> {
    let out = Command::new("/usr/sbin/lsof")
        .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-F", "c"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        if let Some(name) = line.strip_prefix('c') {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn find_process_name_for_port(_port: u16) -> Option<String> {
    None
}

/// Only called as a fallback if NO local proxy port was found (keeps common path < 40ms).
#[cfg(target_os = "windows")]
fn detect_tun_adapters() -> Vec<String> {
    let mut cmd = Command::new("ipconfig");
    cmd.creation_flags(CREATE_NO_WINDOW);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut results = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.ends_with(':') && !trimmed.starts_with("Windows") {
            let lower = trimmed.to_lowercase();
            if lower.contains("tun")
                || lower.contains("vpn")
                || lower.contains("wireguard")
                || lower.contains("clash")
                || lower.contains("sing")
                || lower.contains("tailscale")
                || lower.contains("warp")
                || lower.contains("tap")
            {
                results.push(trimmed.trim_end_matches(':').to_string());
            }
        }
    }
    results
}

#[cfg(target_os = "macos")]
fn detect_tun_adapters() -> Vec<String> {
    // Only treat a utun* interface as an active VPN TUN if it actually owns a default / split-default IPv4 route.
    let Ok(out) = Command::new("/usr/sbin/netstat")
        .args(["-rn", "-f", "inet"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut results = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            let dst = cols[0];
            let iface = cols[3];
            if iface.starts_with("utun")
                && matches!(dst, "default" | "0/1" | "0.0.0.0/1" | "128.0/1" | "128.0.0.0/1")
                && !results.iter().any(|x| x == iface)
            {
                results.push(iface.to_string());
            }
        }
    }
    results
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn detect_tun_adapters() -> Vec<String> {
    Vec::new()
}

pub fn detect_local_vpn(runtime_dir: &Path) -> DetectedLocalVpn {
    let current_sys = sysproxy::read_current_system_proxy();
    let raw_system_proxy = current_sys
        .as_ref()
        .filter(|s| s.proxy_enable == 1 && !s.proxy_server.trim().is_empty())
        .map(|s| s.proxy_server.clone());

    let mut candidate_targets: Vec<(String, u16, &'static str)> = Vec::new();

    // 1. Check current Windows System Proxy first (fast path, usually hits in < 5ms!)
    if let Some(ref raw) = raw_system_proxy {
        if let Some((host, port)) = parse_proxy_server_str(raw) {
            if !is_our_own_port(port) {
                candidate_targets.push((host, port, "系统代理"));
            }
        }
    }

    // 2. If System Proxy is currently pointing to claude-sk (shield active), recover original VPN from backup
    if let Some(backup) = sysproxy::load_saved_backup(runtime_dir) {
        if backup.proxy_enable == 1 {
            if let Some((host, port)) = parse_proxy_server_str(&backup.proxy_server) {
                if !is_our_own_port(port)
                    && !candidate_targets
                        .iter()
                        .any(|(h, p, _)| h == &host && *p == port)
                {
                    candidate_targets.push((host, port, "原系统 VPN"));
                }
            }
        }
    }

    // 3. Fallback: scan common local VPN listening ports
    for &port in COMMON_VPN_PORTS {
        if !is_our_own_port(port)
            && !candidate_targets
                .iter()
                .any(|(h, p, _)| h == "127.0.0.1" && *p == port)
        {
            candidate_targets.push(("127.0.0.1".to_string(), port, "本机监听端口"));
        }
    }

    for (host, port, source) in candidate_targets {
        if let Some(protocol) = probe_local_proxy_protocol(&host, port) {
            let process_name = find_process_name_for_port(port);
            let proc_desc = process_name
                .as_deref()
                .map(|p| format!("{p} · "))
                .unwrap_or_default();
            let proto_label = match protocol {
                IspProtocol::Socks5 => "SOCKS5",
                IspProtocol::Http => "HTTP",
            };
            return DetectedLocalVpn {
                detected: true,
                kind: LocalVpnKind::LocalProxy,
                protocol,
                host: host.clone(),
                port,
                process_name,
                raw_system_proxy,
                tun_adapters: Vec::new(),
                detail: format!(
                    "已通过{source}识别本机 VPN：{proc_desc}{host}:{port}（{proto_label}）"
                ),
            };
        }
    }

    // 4. Fallback only when no local proxy port exists: check TUN VPN adapters
    let tun_adapters = detect_tun_adapters();
    if !tun_adapters.is_empty() {
        return DetectedLocalVpn {
            detected: true,
            kind: LocalVpnKind::TunPassthrough,
            protocol: IspProtocol::Http,
            host: "127.0.0.1".to_string(),
            port: 0,
            process_name: None,
            raw_system_proxy,
            tun_adapters: tun_adapters.clone(),
            detail: format!(
                "已检测到全局 VPN 虚拟网卡（{}），将直接借道该 VPN 串联静态 ISP",
                tun_adapters[0]
            ),
        };
    }

    DetectedLocalVpn {
        detected: false,
        kind: LocalVpnKind::Direct,
        protocol: IspProtocol::Http,
        host: "direct".to_string(),
        port: 0,
        process_name: None,
        raw_system_proxy,
        tun_adapters,
        detail: "未检测到本机前置 VPN，将使用直连网络模式连接静态 ISP（如已开启 VPN 请点「重新检测」或下方手动指定端口）。"
            .to_string(),
    }
}

fn guess_protocol_by_port(port: u16) -> IspProtocol {
    match port {
        12323 | 51523 | 8080 | 3128 | 8000 | 8888 | 9000 => IspProtocol::Http,
        _ => IspProtocol::Socks5,
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

async fn open_tunnel_to_isp(
    local_vpn: &LocalVpnConfig,
    isp_host: &str,
    isp_port: u16,
) -> Result<AsyncTcpStream, String> {
    if matches!(local_vpn.kind, LocalVpnKind::TunPassthrough | LocalVpnKind::Direct) {
        return timeout(
            Duration::from_secs(3),
            AsyncTcpStream::connect((isp_host, isp_port)),
        )
        .await
        .map_err(|_| "连接 ISP 超时".to_string())?
        .map_err(|e| format!("连接 ISP 失败: {e}"));
    }

    let mut stream = timeout(
        Duration::from_secs(2),
        AsyncTcpStream::connect((local_vpn.host.as_str(), local_vpn.port)),
    )
    .await
    .map_err(|_| "连接本机 VPN 超时".to_string())?
    .map_err(|e| format!("连接本机 VPN 失败: {e}"))?;

    match local_vpn.protocol {
        IspProtocol::Socks5 => {
            // SOCKS5 No-Auth handshake
            stream
                .write_all(&[0x05, 0x01, 0x00])
                .await
                .map_err(|e| e.to_string())?;
            let mut resp = [0u8; 2];
            timeout(Duration::from_secs(2), stream.read_exact(&mut resp))
                .await
                .map_err(|_| "本机 VPN SOCKS5 握手超时".to_string())?
                .map_err(|e| e.to_string())?;
            if resp != [0x05, 0x00] {
                return Err("本机 VPN SOCKS5 握手失败".to_string());
            }

            // SOCKS5 CONNECT to isp_host:isp_port
            let mut req = Vec::with_capacity(64);
            req.extend_from_slice(&[0x05, 0x01, 0x00]);
            if let Ok(ipv4) = isp_host.parse::<Ipv4Addr>() {
                req.push(0x01);
                req.extend_from_slice(&ipv4.octets());
            } else {
                let host_bytes = isp_host.as_bytes();
                if host_bytes.len() > 255 {
                    return Err("ISP 主机名过长".to_string());
                }
                req.push(0x03);
                req.push(host_bytes.len() as u8);
                req.extend_from_slice(host_bytes);
            }
            req.extend_from_slice(&isp_port.to_be_bytes());
            stream.write_all(&req).await.map_err(|e| e.to_string())?;

            let mut hdr = [0u8; 4];
            timeout(Duration::from_secs(3), stream.read_exact(&mut hdr))
                .await
                .map_err(|_| "经本机 VPN 连接 ISP 超时".to_string())?
                .map_err(|e| e.to_string())?;
            if hdr[0] != 0x05 || hdr[1] != 0x00 {
                return Err(format!("本机 VPN 转发至 ISP 失败 (code={})", hdr[1]));
            }
            match hdr[3] {
                0x01 => {
                    let mut rest = [0u8; 6];
                    stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
                }
                0x03 => {
                    let mut len_b = [0u8; 1];
                    stream.read_exact(&mut len_b).await.map_err(|e| e.to_string())?;
                    let mut rest = vec![0u8; len_b[0] as usize + 2];
                    stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
                }
                0x04 => {
                    let mut rest = [0u8; 18];
                    stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
                }
                _ => {}
            }
            Ok(stream)
        }
        IspProtocol::Http => {
            let connect_req = format!(
                "CONNECT {isp_host}:{isp_port} HTTP/1.1\r\nHost: {isp_host}:{isp_port}\r\n\r\n"
            );
            stream
                .write_all(connect_req.as_bytes())
                .await
                .map_err(|e| e.to_string())?;
            let mut buf = [0u8; 512];
            let n = timeout(Duration::from_secs(3), stream.read(&mut buf))
                .await
                .map_err(|_| "经本机 VPN HTTP 隧道超时".to_string())?
                .map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&buf[..n]);
            if !text.starts_with("HTTP/") || !text.contains(" 200") {
                return Err("本机 VPN HTTP CONNECT 隧道建立失败".to_string());
            }
            Ok(stream)
        }
    }
}

/// Real wire-level auto-detection of whether the user's ISP proxy speaks HTTP or SOCKS5.
/// Falls back to smart port heuristic only if the ISP is temporarily unreachable.
pub async fn auto_detect_isp_protocol(
    isp: &IspLandingConfig,
    local_vpn: &LocalVpnConfig,
) -> IspProtocol {
    if isp.explicit_protocol {
        return isp.protocol.clone();
    }

    let isp_host = isp.server.trim();
    let isp_port = isp.port;

    // 1. Live SOCKS5 greeting probe (distinguishes SOCKS5 vs HTTP in 1 round-trip!)
    if let Ok(mut stream) = open_tunnel_to_isp(local_vpn, isp_host, isp_port).await {
        let hello = [0x05u8, 0x02, 0x00, 0x02];
        if stream.write_all(&hello).await.is_ok() {
            let mut buf = [0u8; 2];
            if let Ok(Ok(_)) =
                timeout(Duration::from_millis(1800), stream.read_exact(&mut buf)).await
            {
                if buf[0] == 0x05 {
                    return IspProtocol::Socks5;
                }
                if buf[0] == b'H' && buf[1] == b'T' {
                    return IspProtocol::Http;
                }
            }
        }
    }

    // 2. Live HTTP CONNECT probe (catches HTTP proxies that silently drop binary SOCKS5 bytes)
    if let Ok(mut stream) = open_tunnel_to_isp(local_vpn, isp_host, isp_port).await {
        let auth_hdr = match (
            isp.username.as_deref().filter(|s| !s.is_empty()),
            isp.password.as_deref(),
        ) {
            (Some(u), Some(p)) => {
                let encoded = base64_encode(format!("{u}:{p}").as_bytes());
                format!("Proxy-Authorization: Basic {encoded}\r\n")
            }
            _ => String::new(),
        };
        let req = format!(
            "CONNECT api.ipify.org:443 HTTP/1.1\r\nHost: api.ipify.org:443\r\n{auth_hdr}\r\n"
        );
        if stream.write_all(req.as_bytes()).await.is_ok() {
            let mut buf = [0u8; 16];
            if let Ok(Ok(n)) = timeout(Duration::from_millis(1800), stream.read(&mut buf)).await {
                if n >= 5 && &buf[..5] == b"HTTP/" {
                    return IspProtocol::Http;
                }
            }
        }
    }

    // 3. Offline / Safe Mode fallback heuristic
    guess_protocol_by_port(isp_port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_various_proxy_server_formats() {
        assert_eq!(
            parse_proxy_server_str("127.0.0.1:7890"),
            Some(("127.0.0.1".to_string(), 7890))
        );
        assert_eq!(
            parse_proxy_server_str("http=127.0.0.1:7897;https=127.0.0.1:7897"),
            Some(("127.0.0.1".to_string(), 7897))
        );
        assert_eq!(
            parse_proxy_server_str("socks5://localhost:10808"),
            Some(("127.0.0.1".to_string(), 10808))
        );
        assert_eq!(parse_proxy_server_str(""), None);
    }

    #[test]
    fn guesses_protocol_by_common_ports() {
        assert_eq!(guess_protocol_by_port(12323), IspProtocol::Http);
        assert_eq!(guess_protocol_by_port(8080), IspProtocol::Http);
        assert_eq!(guess_protocol_by_port(1080), IspProtocol::Socks5);
    }
}
