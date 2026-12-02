use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RoutingMode {
    Rule,
    Global,
}

impl Default for RoutingMode {
    fn default() -> Self {
        Self::Rule
    }
}

impl RoutingMode {
    pub fn as_mihomo_mode(&self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Global => "global",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IspProtocol {
    Socks5,
    Http,
}

impl Default for IspProtocol {
    fn default() -> Self {
        Self::Socks5
    }
}

impl IspProtocol {
    pub fn as_mihomo_type(&self) -> &'static str {
        match self {
            Self::Socks5 => "socks5",
            Self::Http => "http",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IspScope {
    AiOnly,
    AllOverseas,
}

impl Default for IspScope {
    fn default() -> Self {
        Self::AiOnly
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RelayMode {
    LocalVpn,
    Direct,
}

impl Default for RelayMode {
    fn default() -> Self {
        Self::LocalVpn
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LocalVpnKind {
    LocalProxy,
    TunPassthrough,
    Direct,
}

impl Default for LocalVpnKind {
    fn default() -> Self {
        Self::LocalProxy
    }
}

fn default_localhost() -> String {
    "127.0.0.1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalVpnConfig {
    #[serde(default)]
    pub kind: LocalVpnKind,
    #[serde(default)]
    pub protocol: IspProtocol,
    #[serde(default = "default_localhost")]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub process_name: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedLocalVpn {
    pub detected: bool,
    pub kind: LocalVpnKind,
    pub protocol: IspProtocol,
    pub host: String,
    pub port: u16,
    pub process_name: Option<String>,
    pub raw_system_proxy: Option<String>,
    pub tun_adapters: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalVpnQuickSetupInput {
    pub isp_landing: IspLandingConfig,
    #[serde(default)]
    pub local_vpn: Option<LocalVpnConfig>,
    #[serde(default)]
    pub routing_mode: RoutingMode,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IspLandingConfig {
    pub enabled: bool,
    #[serde(default)]
    pub protocol: IspProtocol,
    #[serde(default)]
    pub explicit_protocol: bool,
    pub server: String,
    pub port: u16,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub scope: IspScope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentSafety {
    pub os: String,
    pub safe_mode: bool,
    pub reason: String,
    pub external_egress_guard_detected: bool,
    pub mihomo_binary_found: bool,
    pub mihomo_binary_path: Option<String>,
    pub app_data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerProfile {
    #[serde(default)]
    pub relay_mode: RelayMode,
    #[serde(default)]
    pub local_vpn: Option<LocalVpnConfig>,
    pub label: String,
    pub server_ip: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub isp_landing: Option<IspLandingConfig>,
    #[serde(default)]
    pub routing_mode: RoutingMode,
}

impl ServerProfile {
    pub fn active_isp(&self) -> Option<&IspLandingConfig> {
        self.isp_landing
            .as_ref()
            .filter(|isp| isp.enabled && !isp.server.trim().is_empty() && isp.port > 0)
    }

    pub fn expected_claude_egress_ip(&self) -> String {
        if let Some(isp) = self.active_isp() {
            isp.server.trim().to_string()
        } else {
            self.server_ip.trim().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortProbeResult {
    pub host: String,
    pub port: u16,
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShieldStatus {
    pub shield_active: bool,
    pub mihomo_running: bool,
    pub sysproxy_active: bool,
    pub relay_mode: RelayMode,
    pub local_vpn_target: Option<String>,
    pub routing_mode: RoutingMode,
    pub safe_mode: bool,
    pub active_server_ip: Option<String>,
    pub active_isp_ip: Option<String>,
    pub expected_egress_ip: Option<String>,
    pub mixed_port: u16,
    pub controller_port: u16,
    pub last_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunBundle {
    pub mihomo_config: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeItem {
    pub id: String,
    pub name: String,
    pub status: String, // "pass" | "warn" | "fail"
    pub detail: String,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckReport {
    pub checked_at: String,
    pub overall: String, // "pass" | "warn" | "fail"
    pub detected_ipv4: Option<String>,
    pub cloudflare_ip: Option<String>,
    pub cloudflare_loc: Option<String>,
    pub cloudflare_colo: Option<String>,
    pub expected_server_ip: Option<String>,
    pub relay_vps_ip: Option<String>,
    pub isp_chained: bool,
    pub probes: Vec<ProbeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvGuardStatus {
    pub webrtc_protected: bool,
    pub webrtc_browsers: Vec<String>,
    pub current_timezone: String,
    pub target_timezone: Option<String>,
    pub original_timezone: Option<String>,
    pub timezone_synced: bool,
    pub has_backup: bool,
    pub detail: String,
}
