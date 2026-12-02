use rand::{distributions::Alphanumeric, Rng};

use crate::models::{
    DryRunBundle, IspProtocol, IspScope, LocalVpnKind, RoutingMode, ServerProfile,
};

pub const LOCAL_VPN_MIHOMO_TEMPLATE: &str =
    include_str!("../../templates/mihomo/config.local_vpn.yaml.tmpl");

pub fn generate_api_secret() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(24)
        .map(char::from)
        .collect()
}

fn yaml_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn render_mihomo_config(
    profile: &ServerProfile,
    mode: &RoutingMode,
    api_secret: &str,
) -> String {
    let local_kind = profile
        .local_vpn
        .as_ref()
        .map(|v| v.kind.clone())
        .unwrap_or(LocalVpnKind::Direct);

    let mut proxies_block = String::new();

    if let Some(isp) = profile.active_isp() {
        proxies_block.push_str(
            "  # Dedicated Static ISP Landing Proxy (strictly locked for Claude / AI)\n",
        );
        proxies_block.push_str("  - name: \"Landing-Static-ISP\"\n");
        proxies_block.push_str(&format!("    type: {}\n", isp.protocol.as_mihomo_type()));
        proxies_block.push_str(&format!(
            "    server: \"{}\"\n",
            yaml_escape(isp.server.trim())
        ));
        proxies_block.push_str(&format!("    port: {}\n", isp.port));
        if isp.protocol == IspProtocol::Socks5 {
            proxies_block.push_str("    udp: true\n");
        }
        if let Some(user) = isp
            .username
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
        {
            proxies_block.push_str(&format!("    username: \"{}\"\n", yaml_escape(user)));
        }
        if let Some(pass) = isp
            .password
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            proxies_block.push_str(&format!("    password: \"{}\"\n", yaml_escape(pass)));
        }
        if local_kind == LocalVpnKind::LocalProxy {
            proxies_block.push_str("    dialer-proxy: \"Local-VPN-Relay\"\n");
        }
    }

    let (overseas_proxies, global_fallback) = match local_kind {
        LocalVpnKind::LocalProxy => {
            let (host, port, proto) = if let Some(v) = profile.local_vpn.as_ref() {
                (v.host.trim().to_string(), v.port, v.protocol.clone())
            } else {
                ("127.0.0.1".to_string(), 7890, IspProtocol::Socks5)
            };
            proxies_block.push_str(
                "\n  # Existing local upstream proxy acting purely as first-hop transport\n",
            );
            proxies_block.push_str("  - name: \"Local-VPN-Relay\"\n");
            proxies_block.push_str(&format!("    type: {}\n", proto.as_mihomo_type()));
            proxies_block.push_str(&format!("    server: \"{}\"\n", yaml_escape(&host)));
            proxies_block.push_str(&format!("    port: {}\n", port));
            if proto == IspProtocol::Socks5 {
                proxies_block.push_str("    udp: true\n");
            }

            let scope = profile
                .active_isp()
                .map(|i| i.scope.clone())
                .unwrap_or(IspScope::AiOnly);
            let overseas = match scope {
                IspScope::AiOnly => {
                    "      - \"Local-VPN-Relay\"\n      - \"Landing-Static-ISP\"".to_string()
                }
                IspScope::AllOverseas => {
                    "      - \"Landing-Static-ISP\"\n      - \"Local-VPN-Relay\"".to_string()
                }
            };
            (overseas, "      - \"Local-VPN-Relay\"".to_string())
        }
        LocalVpnKind::TunPassthrough | LocalVpnKind::Direct => {
            let scope = profile
                .active_isp()
                .map(|i| i.scope.clone())
                .unwrap_or(IspScope::AiOnly);
            let overseas = match scope {
                IspScope::AiOnly => {
                    "      - \"DIRECT\"\n      - \"Landing-Static-ISP\"".to_string()
                }
                IspScope::AllOverseas => {
                    "      - \"Landing-Static-ISP\"\n      - \"DIRECT\"".to_string()
                }
            };
            (overseas, "      - \"DIRECT\"".to_string())
        }
    };

    LOCAL_VPN_MIHOMO_TEMPLATE
        .replace("\r\n", "\n")
        .replace("{{ROUTING_MODE}}", mode.as_mihomo_mode())
        .replace("{{API_SECRET}}", api_secret)
        .replace("{{LOCAL_VPN_PROXIES_BLOCK}}", &proxies_block)
        .replace("{{OVERSEAS_PROXIES}}", &overseas_proxies)
        .replace("{{GLOBAL_FALLBACK_PROXIES}}", &global_fallback)
}

pub fn render_dry_run_bundle(profile: &ServerProfile, mode: &RoutingMode) -> DryRunBundle {
    DryRunBundle {
        mihomo_config: render_mihomo_config(profile, mode, "PREVIEW_EPHEMERAL_SECRET"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{IspLandingConfig, LocalVpnConfig, RelayMode};

    fn sample_isp(proto: IspProtocol, scope: IspScope) -> IspLandingConfig {
        IspLandingConfig {
            enabled: true,
            protocol: proto,
            explicit_protocol: true,
            server: "198.51.100.42".to_string(),
            port: 12323,
            username: Some("demo_user".to_string()),
            password: Some("p\"ass\\word".to_string()),
            scope,
        }
    }

    #[test]
    fn renders_chained_local_proxy_config_with_zero_fallback_ai_shield() {
        let profile = ServerProfile {
            relay_mode: RelayMode::LocalVpn,
            local_vpn: Some(LocalVpnConfig {
                kind: LocalVpnKind::LocalProxy,
                protocol: IspProtocol::Socks5,
                host: "127.0.0.1".to_string(),
                port: 7890,
                process_name: Some("clash".to_string()),
                label: None,
            }),
            label: "Test".to_string(),
            server_ip: "127.0.0.1:7890".to_string(),
            created_at: String::new(),
            isp_landing: Some(sample_isp(IspProtocol::Http, IspScope::AiOnly)),
            routing_mode: RoutingMode::Rule,
        };

        let yaml = render_mihomo_config(&profile, &RoutingMode::Rule, "TEST_SECRET");
        assert!(yaml.contains("dialer-proxy: \"Local-VPN-Relay\""));
        assert!(yaml.contains("password: \"p\\\"ass\\\\word\""));
        assert!(yaml.contains("name: \"AI-SHIELD\"\n    type: select\n    proxies:\n      - \"Landing-Static-ISP\""));
        assert!(yaml.contains("name: \"Local-VPN-Relay\""));
        assert!(yaml.contains("port: 7890"));
    }

    #[test]
    fn renders_direct_mode_without_dialer_proxy() {
        let profile = ServerProfile {
            relay_mode: RelayMode::Direct,
            local_vpn: Some(LocalVpnConfig {
                kind: LocalVpnKind::Direct,
                protocol: IspProtocol::Http,
                host: "direct".to_string(),
                port: 0,
                process_name: None,
                label: None,
            }),
            label: "Direct".to_string(),
            server_ip: "direct-network".to_string(),
            created_at: String::new(),
            isp_landing: Some(sample_isp(IspProtocol::Socks5, IspScope::AiOnly)),
            routing_mode: RoutingMode::Rule,
        };

        let yaml = render_mihomo_config(&profile, &RoutingMode::Rule, "TEST_SECRET");
        assert!(!yaml.contains("dialer-proxy"));
        assert!(!yaml.contains("Local-VPN-Relay"));
        assert!(yaml.contains("udp: true"));
        assert!(yaml.contains("name: \"OVERSEAS\"\n    type: select\n    proxies:\n      - \"DIRECT\""));
    }
}
