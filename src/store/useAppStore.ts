import { create } from "zustand";
import { api } from "../lib/tauri";
import type {
  DetectedLocalVpn,
  DryRunBundle,
  EnvGuardStatus,
  EnvironmentSafety,
  HealthCheckReport,
  IspLandingConfig,
  LocalVpnQuickSetupInput,
  NavTab,
  PortProbeResult,
  RoutingMode,
  ServerProfile,
  ShieldStatus,
} from "../types";

interface AppStore {
  activeTab: NavTab;
  safety: EnvironmentSafety | null;
  profile: ServerProfile | null;
  shield: ShieldStatus | null;
  envGuard: EnvGuardStatus | null;
  detectedVpn: DetectedLocalVpn | null;
  detectingVpn: boolean;
  dryRunBundle: DryRunBundle | null;
  healthReport: HealthCheckReport | null;
  portProbe: PortProbeResult | null;

  checkingHealth: boolean;
  togglingShield: boolean;
  updatingEnvGuard: boolean;
  banner: { kind: "info" | "success" | "error"; text: string } | null;

  setActiveTab: (tab: NavTab) => void;
  clearBanner: () => void;
  bootstrap: () => Promise<void>;
  detectLocalVpn: () => Promise<DetectedLocalVpn | null>;
  setupLocalVpnIsp: (
    input: LocalVpnQuickSetupInput,
    autoStartShield?: boolean
  ) => Promise<boolean>;
  importManualProfile: (profile: ServerProfile) => Promise<void>;
  updateIspLanding: (ispLanding: IspLandingConfig | null) => Promise<void>;
  unbindServer: () => Promise<void>;
  setRoutingMode: (mode: RoutingMode) => Promise<void>;
  toggleShield: (enable: boolean) => Promise<void>;
  emergencyRestore: () => Promise<void>;
  applyEnvGuardNow: () => Promise<void>;
  restoreEnvGuard: () => Promise<void>;
  refreshDryRunBundle: () => Promise<void>;
  runHealthCheck: () => Promise<void>;
  probeCurrentServerPort: () => Promise<void>;
}

export const useAppStore = create<AppStore>((set, get) => ({
  activeTab: "connect",
  safety: null,
  profile: null,
  shield: null,
  envGuard: null,
  detectedVpn: null,
  detectingVpn: false,
  dryRunBundle: null,
  healthReport: null,
  portProbe: null,

  checkingHealth: false,
  togglingShield: false,
  updatingEnvGuard: false,
  banner: null,

  setActiveTab: (tab) => set({ activeTab: tab }),
  clearBanner: () => set({ banner: null }),

  bootstrap: async () => {
    try {
      // Only await instant (< 5ms) state calls so first paint never stalls
      const [safety, profile, shield, envGuard] = await Promise.all([
        api.getEnvironmentSafety(),
        api.loadProfile(),
        api.getShieldStatus(),
        api.getEnvGuardStatus(),
      ]);
      set({
        safety,
        profile,
        shield,
        envGuard,
        activeTab: profile ? "shield" : "connect",
      });

      if (profile) {
        void api
          .previewDryRunBundle(profile, profile.routing_mode ?? "rule")
          .then((bundle) => set({ dryRunBundle: bundle }))
          .catch(() => {});
      }

      // Detect local VPN asynchronously in the background without blocking startup
      void get().detectLocalVpn();
    } catch (err) {
      set({
        banner: { kind: "error", text: `初始化状态失败：${String(err)}` },
      });
    }
  },

  detectLocalVpn: async () => {
    set({ detectingVpn: true });
    try {
      const detectedVpn = await api.detectLocalVpn();
      set({ detectedVpn, detectingVpn: false });
      return detectedVpn;
    } catch (err) {
      set({
        detectingVpn: false,
        banner: { kind: "error", text: `扫描本机 VPN 失败：${String(err)}` },
      });
      return null;
    }
  },

  setupLocalVpnIsp: async (input, autoStartShield = false) => {
    set({ togglingShield: true, banner: null });
    try {
      let profile = await api.setupLocalVpnIsp(input);
      let shield = await api.getShieldStatus();
      const envGuard = await api.getEnvGuardStatus().catch(() => get().envGuard);
      const canLiveStart = autoStartShield && !(get().safety?.safe_mode ?? true);

      if (canLiveStart) {
        shield = await api.startShield();
        const refreshed = await api.loadProfile().catch(() => null);
        if (refreshed) profile = refreshed;
      }

      const bundle = await api.previewDryRunBundle(
        profile,
        profile.routing_mode ?? "rule"
      );

      const envSuffix =
        envGuard && (envGuard.webrtc_protected || envGuard.timezone_synced)
          ? ` · ${envGuard.detail}`
          : "";

      set({
        profile,
        shield,
        envGuard,
        dryRunBundle: bundle,
        togglingShield: false,
        activeTab: "shield",
        banner: {
          kind: "success",
          text: canLiveStart
            ? `${shield.last_message || `防泄漏护盾已开启（静态 ISP ${profile.isp_landing?.server ?? ""}）`}${envSuffix}`
            : `静态 ISP (${profile.isp_landing?.server ?? ""}) 配置已保存${envSuffix}`,
        },
      });
      return true;
    } catch (err) {
      const shield = await api.getShieldStatus().catch(() => get().shield);
      set({
        shield,
        togglingShield: false,
        banner: { kind: "error", text: String(err) },
      });
      return false;
    }
  },

  importManualProfile: async (profile) => {
    try {
      const saved = await api.saveProfile(profile);
      const shield = await api.getShieldStatus();
      const envGuard = await api.getEnvGuardStatus().catch(() => get().envGuard);
      const bundle = await api.previewDryRunBundle(
        saved,
        saved.routing_mode ?? "rule"
      );
      set({
        profile: saved,
        shield,
        envGuard,
        dryRunBundle: bundle,
        activeTab: "shield",
        banner: {
          kind: "success",
          text: `已导入配置档案：${saved.label}`,
        },
      });
    } catch (err) {
      set({ banner: { kind: "error", text: String(err) } });
    }
  },

  updateIspLanding: async (ispLanding) => {
    try {
      const updated = await api.updateIspLanding(ispLanding);
      const shield = await api.getShieldStatus();
      const envGuard = await api.getEnvGuardStatus().catch(() => get().envGuard);
      const mode = shield.routing_mode ?? updated.routing_mode ?? "rule";
      const bundle = await api.previewDryRunBundle(updated, mode);
      const detectedProto = updated.isp_landing?.protocol?.toUpperCase() ?? "";
      const envSuffix =
        envGuard && (envGuard.webrtc_protected || envGuard.timezone_synced)
          ? ` · ${envGuard.detail}`
          : "";
      set({
        profile: updated,
        shield,
        envGuard,
        dryRunBundle: bundle,
        banner: {
          kind: "success",
          text: `已更新静态 ISP (${updated.isp_landing?.server}:${updated.isp_landing?.port} · 自动识别为 ${detectedProto})${envSuffix}`,
        },
      });
    } catch (err) {
      set({ banner: { kind: "error", text: String(err) } });
    }
  },

  unbindServer: async () => {
    try {
      await api.clearProfile();
      const shield = await api.getShieldStatus();
      set({
        profile: null,
        shield,
        dryRunBundle: null,
        portProbe: null,
        activeTab: "connect",
        banner: {
          kind: "info",
          text: "已清除当前配置，可重新粘贴静态 ISP 快速开始。",
        },
      });
      void get().detectLocalVpn();
    } catch (err) {
      set({ banner: { kind: "error", text: String(err) } });
    }
  },

  setRoutingMode: async (mode) => {
    try {
      const shield = await api.setRoutingMode(mode);
      const profile = get().profile;
      const updatedProfile = profile ? { ...profile, routing_mode: mode } : null;
      set({ shield, profile: updatedProfile });
      if (updatedProfile) {
        const bundle = await api.previewDryRunBundle(updatedProfile, mode);
        set({ dryRunBundle: bundle });
      }
      set({
        banner: {
          kind: "info",
          text:
            mode === "rule"
              ? "已切换为「规则模式（默认）」：国内与苹果直连，Claude 严锁静态 ISP，普通海外走本机 VPN 省流量。"
              : "已切换为「全局严格模式」：除局域网外，全部外部连接优先走静态 ISP 出口。",
        },
      });
    } catch (err) {
      set({ banner: { kind: "error", text: String(err) } });
    }
  },

  toggleShield: async (enable) => {
    set({ togglingShield: true, banner: null });
    try {
      const shield = enable ? await api.startShield() : await api.stopShield();
      const refreshed = await api.loadProfile().catch(() => null);
      set((s) => ({
        profile: refreshed ?? s.profile,
        shield,
        togglingShield: false,
        banner: {
          kind: "success",
          text: shield.last_message || (enable ? "防泄漏护盾已启动" : "护盾已关闭"),
        },
      }));
    } catch (err) {
      const shield = await api.getShieldStatus();
      set({
        shield,
        togglingShield: false,
        banner: { kind: "error", text: String(err) },
      });
    }
  },

  emergencyRestore: async () => {
    set({ togglingShield: true, banner: null });
    try {
      const shield = await api.emergencyRestoreNetwork();
      const envGuard = await api.getEnvGuardStatus().catch(() => get().envGuard);
      set({
        shield,
        envGuard,
        togglingShield: false,
        banner: {
          kind: "success",
          text: shield.last_message || "已执行网络恢复并还原原有系统代理、时区与 WebRTC。",
        },
      });
    } catch (err) {
      set({
        togglingShield: false,
        banner: { kind: "error", text: String(err) },
      });
    }
  },

  applyEnvGuardNow: async () => {
    set({ updatingEnvGuard: true, banner: null });
    try {
      const envGuard = await api.applyEnvGuardNow();
      set({
        envGuard,
        updatingEnvGuard: false,
        banner: { kind: "success", text: envGuard.detail },
      });
    } catch (err) {
      set({
        updatingEnvGuard: false,
        banner: { kind: "error", text: String(err) },
      });
    }
  },

  restoreEnvGuard: async () => {
    set({ updatingEnvGuard: true, banner: null });
    try {
      const envGuard = await api.restoreEnvGuard();
      set({
        envGuard,
        updatingEnvGuard: false,
        banner: { kind: "success", text: envGuard.detail },
      });
    } catch (err) {
      set({
        updatingEnvGuard: false,
        banner: { kind: "error", text: String(err) },
      });
    }
  },

  refreshDryRunBundle: async () => {
    const { profile, shield } = get();
    if (!profile) return;
    const mode = shield?.routing_mode ?? profile.routing_mode ?? "rule";
    const bundle = await api.previewDryRunBundle(profile, mode);
    set({ dryRunBundle: bundle });
  },

  runHealthCheck: async () => {
    set({ checkingHealth: true, banner: null });
    try {
      const report = await api.runHealthCheck();
      set({ healthReport: report, checkingHealth: false });
    } catch (err) {
      set({
        checkingHealth: false,
        banner: { kind: "error", text: `原生体检执行失败：${String(err)}` },
      });
    }
  },

  probeCurrentServerPort: async () => {
    const profile = get().profile;
    if (!profile?.local_vpn || profile.local_vpn.kind !== "local_proxy") return;
    const res = await api.probeServerPort(
      profile.local_vpn.host,
      profile.local_vpn.port
    );
    set({ portProbe: res });
  },
}));
