import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  DetectedLocalVpn,
  DryRunBundle,
  EnvGuardStatus,
  EnvironmentSafety,
  HealthCheckReport,
  IspLandingConfig,
  LocalVpnQuickSetupInput,
  PortProbeResult,
  RoutingMode,
  ServerProfile,
  ShieldStatus,
} from "../types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export const api = {
  async getEnvironmentSafety(): Promise<EnvironmentSafety> {
    if (!isTauriRuntime()) {
      return {
        os: "browser-preview",
        safe_mode: true,
        reason:
          "当前为纯浏览器前端预览模式（非 Tauri 运行时），所有网络操作已锁定为只读。",
        external_egress_guard_detected: false,
        mihomo_binary_found: false,
        mihomo_binary_path: null,
        app_data_dir: "(browser-preview)",
      };
    }
    return invoke<EnvironmentSafety>("get_environment_safety");
  },

  async detectLocalVpn(): Promise<DetectedLocalVpn> {
    if (!isTauriRuntime()) {
      return {
        detected: false,
        kind: "direct",
        protocol: "http",
        host: "direct",
        port: 0,
        process_name: null,
        raw_system_proxy: null,
        tun_adapters: [],
        detail: "浏览器预览模式无法扫描本机网络代理端口",
      };
    }
    return invoke<DetectedLocalVpn>("detect_local_vpn");
  },

  async setupLocalVpnIsp(
    input: LocalVpnQuickSetupInput
  ): Promise<ServerProfile> {
    return invoke<ServerProfile>("setup_local_vpn_isp", { input });
  },

  async loadProfile(): Promise<ServerProfile | null> {
    if (!isTauriRuntime()) return null;
    return invoke<ServerProfile | null>("load_profile");
  },

  async saveProfile(profile: ServerProfile): Promise<ServerProfile> {
    if (!isTauriRuntime()) return profile;
    return invoke<ServerProfile>("save_profile", { profile });
  },

  async updateIspLanding(
    ispLanding: IspLandingConfig | null
  ): Promise<ServerProfile> {
    return invoke<ServerProfile>("update_isp_landing", {
      ispLanding,
    });
  },

  async clearProfile(): Promise<void> {
    if (!isTauriRuntime()) return;
    return invoke<void>("clear_profile");
  },

  async probeServerPort(host: string, port: number): Promise<PortProbeResult> {
    if (!isTauriRuntime()) {
      return {
        host,
        port,
        reachable: false,
        latency_ms: null,
        error: "浏览器预览模式无法发起原生 TCP 探针",
      };
    }
    return invoke<PortProbeResult>("probe_server_port", { host, port });
  },

  async previewDryRunBundle(
    profile: ServerProfile,
    mode: RoutingMode
  ): Promise<DryRunBundle> {
    if (!isTauriRuntime()) {
      return {
        mihomo_config: "# 请在 Tauri 桌面客户端中预览实时渲染配置",
      };
    }
    return invoke<DryRunBundle>("preview_dry_run_bundle", { profile, mode });
  },

  async getShieldStatus(): Promise<ShieldStatus> {
    if (!isTauriRuntime()) {
      return {
        shield_active: false,
        mihomo_running: false,
        sysproxy_active: false,
        relay_mode: "direct",
        local_vpn_target: null,
        routing_mode: "rule",
        safe_mode: true,
        active_server_ip: null,
        active_isp_ip: null,
        expected_egress_ip: null,
        mixed_port: 17890,
        controller_port: 19090,
        last_message: "浏览器预览模式（只读）",
      };
    }
    return invoke<ShieldStatus>("get_shield_status");
  },

  async setRoutingMode(mode: RoutingMode): Promise<ShieldStatus> {
    if (!isTauriRuntime()) {
      const s = await api.getShieldStatus();
      return { ...s, routing_mode: mode };
    }
    return invoke<ShieldStatus>("set_routing_mode", { mode });
  },

  async startShield(): Promise<ShieldStatus> {
    return invoke<ShieldStatus>("start_shield");
  },

  async stopShield(): Promise<ShieldStatus> {
    return invoke<ShieldStatus>("stop_shield");
  },

  async emergencyRestoreNetwork(): Promise<ShieldStatus> {
    return invoke<ShieldStatus>("emergency_restore_network");
  },

  async getEnvGuardStatus(): Promise<EnvGuardStatus> {
    if (!isTauriRuntime()) {
      return {
        webrtc_protected: false,
        webrtc_browsers: [],
        current_timezone: "America/Los_Angeles",
        target_timezone: null,
        original_timezone: null,
        timezone_synced: false,
        has_backup: false,
        detail: "浏览器预览模式（只读）",
      };
    }
    return invoke<EnvGuardStatus>("get_env_guard_status");
  },

  async applyEnvGuardNow(): Promise<EnvGuardStatus> {
    return invoke<EnvGuardStatus>("apply_env_guard_now");
  },

  async restoreEnvGuard(): Promise<EnvGuardStatus> {
    return invoke<EnvGuardStatus>("restore_env_guard");
  },

  async runHealthCheck(): Promise<HealthCheckReport> {
    return invoke<HealthCheckReport>("run_health_check");
  },

  async openClaudeIpCheckWindow(): Promise<void> {
    if (!isTauriRuntime()) {
      window.open("https://ip.net.coffee/claude/", "_blank", "noopener");
      return;
    }
    return invoke<void>("open_claude_ip_check_window");
  },

  async reloadClaudeIpCheckWindow(): Promise<void> {
    if (!isTauriRuntime()) {
      window.open("https://ip.net.coffee/claude/", "_blank", "noopener");
      return;
    }
    return invoke<void>("reload_claude_ip_check_window");
  },

  async openExternalUrl(url: string): Promise<void> {
    if (!isTauriRuntime()) {
      window.open(url, "_blank", "noopener");
      return;
    }
    return openUrl(url);
  },
};
