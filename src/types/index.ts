export type RoutingMode = "rule" | "global";

export type IspProtocol = "socks5" | "http";

export type IspScope = "ai_only" | "all_overseas";

export type RelayMode = "local_vpn" | "direct";

export type LocalVpnKind = "local_proxy" | "tun_passthrough" | "direct";

export type NavTab = "connect" | "shield" | "check" | "templates";

export interface LocalVpnConfig {
  kind: LocalVpnKind;
  protocol: IspProtocol;
  host: string;
  port: number;
  process_name: string | null;
  label: string | null;
}

export interface DetectedLocalVpn {
  detected: boolean;
  kind: LocalVpnKind;
  protocol: IspProtocol;
  host: string;
  port: number;
  process_name: string | null;
  raw_system_proxy: string | null;
  tun_adapters: string[];
  detail: string;
}

export interface LocalVpnQuickSetupInput {
  isp_landing: IspLandingConfig;
  local_vpn: LocalVpnConfig | null;
  routing_mode: RoutingMode;
  label: string | null;
}

export interface IspLandingConfig {
  enabled: boolean;
  protocol: IspProtocol;
  explicit_protocol?: boolean;
  server: string;
  port: number;
  username: string | null;
  password: string | null;
  scope: IspScope;
}

export interface EnvironmentSafety {
  os: string;
  safe_mode: boolean;
  reason: string;
  external_egress_guard_detected: boolean;
  mihomo_binary_found: boolean;
  mihomo_binary_path: string | null;
  app_data_dir: string;
}

export interface ServerProfile {
  relay_mode: RelayMode;
  local_vpn: LocalVpnConfig | null;
  label: string;
  server_ip: string;
  created_at: string;
  isp_landing: IspLandingConfig | null;
  routing_mode: RoutingMode;
}

export interface PortProbeResult {
  host: string;
  port: number;
  reachable: boolean;
  latency_ms: number | null;
  error: string | null;
}

export interface ShieldStatus {
  shield_active: boolean;
  mihomo_running: boolean;
  sysproxy_active: boolean;
  relay_mode: RelayMode;
  local_vpn_target: string | null;
  routing_mode: RoutingMode;
  safe_mode: boolean;
  active_server_ip: string | null;
  active_isp_ip: string | null;
  expected_egress_ip: string | null;
  mixed_port: number;
  controller_port: number;
  last_message: string;
}

export interface DryRunBundle {
  mihomo_config: string;
}

export interface ProbeItem {
  id: string;
  name: string;
  status: "pass" | "warn" | "fail";
  detail: string;
  latency_ms: number | null;
}

export interface HealthCheckReport {
  checked_at: string;
  overall: "pass" | "warn" | "fail";
  detected_ipv4: string | null;
  cloudflare_ip: string | null;
  cloudflare_loc: string | null;
  cloudflare_colo: string | null;
  expected_server_ip: string | null;
  relay_vps_ip: string | null;
  isp_chained: boolean;
  probes: ProbeItem[];
}

export interface EnvGuardStatus {
  webrtc_protected: boolean;
  webrtc_browsers: string[];
  current_timezone: string;
  target_timezone: string | null;
  original_timezone: string | null;
  timezone_synced: boolean;
  has_backup: boolean;
  detail: string;
}
