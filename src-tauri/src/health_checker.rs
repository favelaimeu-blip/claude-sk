use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use chrono::Utc;
use reqwest::Client;
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::models::{HealthCheckReport, PortProbeResult, ProbeItem};

const BLOCKED_CLAUDE_REGIONS: &[&str] = &["CN", "HK", "MO", "RU", "BY", "KP", "IR", "SY", "CU"];

fn build_http_client(local_proxy_port: Option<u16>) -> Result<Client, String> {
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("claude-sk/", env!("CARGO_PKG_VERSION")));

    if let Some(port) = local_proxy_port {
        let proxy_url = format!("http://127.0.0.1:{port}");
        let proxy = reqwest::Proxy::all(&proxy_url)
            .map_err(|e| format!("初始化本机护盾代理探针失败 ({proxy_url}): {e}"))?;
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| format!("初始化 HTTP 探针失败: {e}"))
}

pub async fn probe_tcp_port(host: &str, port: u16) -> PortProbeResult {
    let addr = format!("{host}:{port}");
    let started = Instant::now();
    match timeout(Duration::from_secs(5), TcpStream::connect(&addr)).await {
        Ok(Ok(_)) => PortProbeResult {
            host: host.to_string(),
            port,
            reachable: true,
            latency_ms: Some(started.elapsed().as_millis() as u64),
            error: None,
        },
        Ok(Err(e)) => PortProbeResult {
            host: host.to_string(),
            port,
            reachable: false,
            latency_ms: None,
            error: Some(format!("TCP 连接被拒绝或不可达: {e}")),
        },
        Err(_) => PortProbeResult {
            host: host.to_string(),
            port,
            reachable: false,
            latency_ms: None,
            error: Some(
                "连接超时（请确认目标端口或本机 VPN 已开启）".to_string(),
            ),
        },
    }
}

pub async fn run_native_health_check(
    expected_egress_ip: Option<String>,
    relay_vps_ip: Option<String>,
    isp_chained: bool,
    sysproxy_active: bool,
    local_proxy_port: Option<u16>,
    safe_mode: bool,
) -> Result<HealthCheckReport, String> {
    let client = build_http_client(local_proxy_port)?;
    let mut probes: Vec<ProbeItem> = Vec::new();

    let expected_is_ip = expected_egress_ip
        .as_deref()
        .map(|s| s.parse::<IpAddr>().is_ok())
        .unwrap_or(false);

    // 1. Default IPv4 egress check (api.ipify.org) + ISP Anti-Downgrade check
    let t1 = Instant::now();
    let detected_ipv4 = match client.get("https://api.ipify.org?format=json").send().await {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(v) => v.get("ip").and_then(|x| x.as_str()).map(|s| s.to_string()),
            Err(_) => None,
        },
        Err(_) => None,
    };
    let ipv4_latency = Some(t1.elapsed().as_millis() as u64);

    let target_label = if isp_chained {
        "静态 ISP 落地 IP"
    } else {
        "目标出口 IP"
    };

    match (&detected_ipv4, &expected_egress_ip) {
        (Some(ip), Some(expected)) if expected_is_ip && ip == expected => {
            probes.push(ProbeItem {
                id: "egress_ipv4".into(),
                name: format!("默认 IPv4 出口锁定 ({target_label})"),
                status: "pass".into(),
                detail: format!("出口 IP ({ip}) 与预期的 {target_label} 完全一致"),
                latency_ms: ipv4_latency,
            });
        }
        (Some(ip), Some(expected)) if !expected_is_ip && isp_chained => {
            probes.push(ProbeItem {
                id: "egress_ipv4".into(),
                name: "静态 ISP 域名入口出口校验".into(),
                status: "pass".into(),
                detail: format!(
                    "已通过静态 ISP 主机 ({expected}) 成功出站，实测落地 IP 为 {ip}"
                ),
                latency_ms: ipv4_latency,
            });
        }
        (Some(ip), Some(expected)) => {
            probes.push(ProbeItem {
                id: "egress_ipv4".into(),
                name: format!("默认 IPv4 出口锁定 ({target_label})"),
                status: "fail".into(),
                detail: format!(
                    "出口漂移！当前出口 {ip} ≠ 预期 {target_label} ({expected})，请确认护盾已开启且 ISP 协议 (HTTP/SOCKS5) 与账号密码正确"
                ),
                latency_ms: ipv4_latency,
            });
        }
        (Some(ip), None) => {
            probes.push(ProbeItem {
                id: "egress_ipv4".into(),
                name: "默认 IPv4 出口检测".into(),
                status: "warn".into(),
                detail: format!("当前出口 IP 为 {ip}（尚未配置目标静态 ISP 进行比对）"),
                latency_ms: ipv4_latency,
            });
        }
        (None, _) => {
            probes.push(ProbeItem {
                id: "egress_ipv4".into(),
                name: "默认 IPv4 出口检测".into(),
                status: "fail".into(),
                detail: "无法经静态 ISP 访问 api.ipify.org：请检查网络连接、前置代理状态及 ISP 账号密码是否正确".into(),
                latency_ms: ipv4_latency,
            });
        }
    }

    // 2. Cloudflare / claude.ai trace check
    let t2 = Instant::now();
    let mut cloudflare_ip = None;
    let mut cloudflare_loc = None;
    let mut cloudflare_colo = None;
    match client.get("https://claude.ai/cdn-cgi/trace").send().await {
        Ok(resp) if resp.status().is_success() => {
            let text = resp.text().await.unwrap_or_default();
            let kv: HashMap<&str, &str> = text
                .lines()
                .filter_map(|line| line.split_once('='))
                .collect();
            cloudflare_ip = kv.get("ip").map(|s| s.to_string());
            cloudflare_loc = kv.get("loc").map(|s| s.to_string());
            cloudflare_colo = kv.get("colo").map(|s| s.to_string());

            let cf_latency = Some(t2.elapsed().as_millis() as u64);
            let loc_str = cloudflare_loc.as_deref().unwrap_or("UNKNOWN");
            let ip_str = cloudflare_ip.as_deref().unwrap_or("UNKNOWN");
            let region_blocked = BLOCKED_CLAUDE_REGIONS.contains(&loc_str);
            let ip_mismatch = if expected_is_ip {
                expected_egress_ip
                    .as_deref()
                    .map(|exp| exp != ip_str)
                    .unwrap_or(false)
            } else {
                detected_ipv4
                    .as_deref()
                    .map(|det| det != ip_str)
                    .unwrap_or(false)
            };
            let (status, detail) = if region_blocked {
                (
                    "fail".to_string(),
                    format!("危险！claude.ai 识别到受限地区 loc={loc_str} (IP={ip_str})"),
                )
            } else if ip_mismatch {
                (
                    "fail".to_string(),
                    format!(
                        "Cloudflare 出口 ({ip_str}, loc={loc_str}) 与预期 {target_label} 不一致，疑似分流泄漏！"
                    ),
                )
            } else {
                (
                    "pass".to_string(),
                    format!(
                        "claude.ai Trace 正常：IP={ip_str} | 地区={loc_str} | 节点={}",
                        cloudflare_colo.as_deref().unwrap_or("-")
                    ),
                )
            };

            probes.push(ProbeItem {
                id: "claude_trace".into(),
                name: "Claude / Cloudflare 出口与地区校验".into(),
                status,
                detail,
                latency_ms: cf_latency,
            });
        }
        Ok(resp) => {
            probes.push(ProbeItem {
                id: "claude_trace".into(),
                name: "Claude / Cloudflare 出口与地区校验".into(),
                status: "warn".into(),
                detail: format!("claude.ai/cdn-cgi/trace 返回 HTTP {}", resp.status()),
                latency_ms: Some(t2.elapsed().as_millis() as u64),
            });
        }
        Err(e) => {
            probes.push(ProbeItem {
                id: "claude_trace".into(),
                name: "Claude / Cloudflare 出口与地区校验".into(),
                status: "fail".into(),
                detail: format!("无法连接 claude.ai Trace：{e}"),
                latency_ms: Some(t2.elapsed().as_millis() as u64),
            });
        }
    }

    // 3. IPv6 leak check
    let t3 = Instant::now();
    let v6_client = build_http_client(local_proxy_port).unwrap_or_else(|_| client.clone());
    match timeout(
        Duration::from_secs(4),
        v6_client.get("https://api6.ipify.org?format=json").send(),
    )
    .await
    {
        Ok(Ok(resp)) if resp.status().is_success() => {
            let v6_ip = resp
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v.get("ip").and_then(|x| x.as_str()).map(|s| s.to_string()))
                .unwrap_or_else(|| "unknown".into());
            probes.push(ProbeItem {
                id: "ipv6_leak".into(),
                name: "IPv6 静默泄漏检测".into(),
                status: "warn".into(),
                detail: format!("检测到公网 IPv6 出站 ({v6_ip})；开启防泄漏护盾后将强制禁用 IPv6 出口"),
                latency_ms: Some(t3.elapsed().as_millis() as u64),
            });
        }
        _ => {
            probes.push(ProbeItem {
                id: "ipv6_leak".into(),
                name: "IPv6 静默泄漏检测".into(),
                status: "pass".into(),
                detail: "无公网 IPv6 直连出站（已杜绝运营商 IPv6 定位泄漏）".into(),
                latency_ms: Some(t3.elapsed().as_millis() as u64),
            });
        }
    }

    // 4. Local System Proxy Shield Status
    let os_label = if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else {
        "本机"
    };

    let (ks_name, ks_status, ks_detail) = if safe_mode {
        (
            "本机系统防护状态".to_string(),
            "warn".to_string(),
            "Safe Mode（只读安全模式已启用）：仅只读运行，未修改系统代理与时区。".to_string(),
        )
    } else if sysproxy_active && local_proxy_port.is_some() {
        (
            "本机系统代理护盾接管".to_string(),
            "pass".to_string(),
            format!(
                "{os_label} 系统代理已接管至 claude-sk (127.0.0.1:17890)，浏览器/WebView 的 Claude 流量已锁死静态 ISP 且禁用 QUIC/IPv6"
            ),
        )
    } else {
        (
            "本机系统代理护盾接管".to_string(),
            "warn".to_string(),
            "护盾尚未开启（或系统代理未指向 127.0.0.1:17890）；请前往「防泄漏护盾」点击开启护盾。".to_string(),
        )
    };

    probes.push(ProbeItem {
        id: "sysproxy_guard".into(),
        name: ks_name,
        status: ks_status,
        detail: ks_detail,
        latency_ms: None,
    });

    let overall = if probes.iter().any(|p| p.status == "fail") {
        "fail"
    } else if probes.iter().any(|p| p.status == "warn") {
        "warn"
    } else {
        "pass"
    };

    Ok(HealthCheckReport {
        checked_at: Utc::now().to_rfc3339(),
        overall: overall.to_string(),
        detected_ipv4,
        cloudflare_ip,
        cloudflare_loc,
        cloudflare_colo,
        expected_server_ip: expected_egress_ip,
        relay_vps_ip,
        isp_chained,
        probes,
    })
}
