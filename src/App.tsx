import { useEffect } from "react";
import {
  FileCode2,
  Radar,
  Shield,
  ShieldCheck,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { ConnectServer } from "./pages/ConnectServer";
import { LeakCheck } from "./pages/LeakCheck";
import { ShieldDashboard } from "./pages/ShieldDashboard";
import { TemplateInspector } from "./pages/TemplateInspector";
import { useAppStore } from "./store/useAppStore";
import type { NavTab } from "./types";

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof Shield }[] = [
  { id: "connect", label: "快速配置", icon: SlidersHorizontal },
  { id: "shield", label: "防泄漏护盾", icon: Shield },
  { id: "check", label: "标准体检", icon: Radar },
  { id: "templates", label: "规则审查", icon: FileCode2 },
];

export default function App() {
  const {
    activeTab,
    setActiveTab,
    bootstrap,
    safety,
    profile,
    shield,
    banner,
    clearBanner,
  } = useAppStore();

  useEffect(() => {
    void bootstrap();
  }, [bootstrap]);

  return (
    <div className="flex h-screen overflow-hidden bg-[#F5F5F7] text-[#1D1D1F]">
      {/* macOS Translucent Sidebar */}
      <aside className="apple-sidebar flex w-[232px] shrink-0 flex-col px-3.5 py-5 select-none">
        {/* Brand Header */}
        <div className="mb-6 flex items-center gap-3 px-2">
          <div className="flex h-9 w-9 items-center justify-center rounded-[11px] bg-gradient-to-b from-[#38A2FF] via-[#007AFF] to-[#3B49DF] shadow-[0_2px_8px_rgba(0,122,255,0.32)]">
            <ShieldCheck className="h-5 w-5 text-white" strokeWidth={2} />
          </div>
          <div>
            <div className="text-[14px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
              claude-sk
            </div>
            <div className="text-[11px] text-[#86868B]">
              独立防泄漏护盾
            </div>
          </div>
        </div>

        {/* Navigation */}
        <nav className="space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setActiveTab(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-[10px] px-3 py-2 text-[13px] font-medium transition-all duration-150 ${
                  active
                    ? "bg-[#007AFF] text-white shadow-[0_1px_4px_rgba(0,122,255,0.3)]"
                    : "text-[#3A3A3C] hover:bg-black/[0.045] hover:text-[#1D1D1F]"
                }`}
              >
                <Icon
                  className={`h-4 w-4 ${active ? "text-white" : "text-[#6E6E73]"}`}
                  strokeWidth={1.85}
                />
                {item.label}
              </button>
            );
          })}
        </nav>

        {/* Minimalist Bottom Status Card */}
        <div className="mt-auto space-y-2 pt-4">
          <div className="rounded-[14px] border border-black/[0.06] bg-white/75 p-3 shadow-[0_1px_2px_rgba(0,0,0,0.02)]">
            <div className="flex items-center justify-between text-[11px]">
              <span className="text-[#86868B]">运行状态</span>
              <span className="inline-flex items-center gap-1.5 font-medium text-[#1D1D1F]">
                <span
                  className={`h-2 w-2 rounded-full ${
                    shield?.shield_active
                      ? "bg-[#34C759]"
                      : profile
                        ? "bg-[#007AFF]"
                        : "bg-[#C7C7CC]"
                  }`}
                />
                {shield?.shield_active
                  ? "保护中"
                  : profile
                    ? "已就绪"
                    : "待配置"}
              </span>
            </div>
            {profile && (
              <div className="mt-2 space-y-0.5 border-t border-black/[0.05] pt-2 font-mono text-[11px] text-[#6E6E73]">
                <div className="truncate">
                  {profile.relay_mode === "direct" ||
                  profile.local_vpn?.kind === "direct"
                    ? "NET · Direct"
                    : `VPN · ${profile.server_ip}`}
                </div>
                {profile.isp_landing?.enabled &&
                  profile.isp_landing.server.trim() && (
                    <div className="truncate text-[#248A3D]">
                      ISP · {profile.isp_landing.server}
                    </div>
                  )}
              </div>
            )}
          </div>

          {safety && (
            <div className="flex items-center justify-between px-2 text-[11px] text-[#86868B]">
              <span>
                {safety.safe_mode ? "Safe Mode（只读）" : "独立运行环境"}
              </span>
              <span className="uppercase">{safety.os}</span>
            </div>
          )}
        </div>
      </aside>

      {/* Main Content Canvas */}
      <main className="relative flex flex-1 flex-col overflow-hidden bg-[#F5F5F7]">
        {/* Floating Apple Glass Notification Pill */}
        {banner && (
          <div className="pointer-events-none absolute inset-x-0 top-4 z-30 flex justify-center px-6">
            <div
              className={`apple-glass pointer-events-auto flex max-w-2xl items-center gap-3 rounded-2xl border px-4 py-2.5 text-[12.5px] shadow-[0_8px_28px_rgba(0,0,0,0.08)] ${
                banner.kind === "error"
                  ? "border-[#FF3B30]/25 text-[#D70015]"
                  : banner.kind === "success"
                    ? "border-[#34C759]/30 text-[#1D6F34]"
                    : "border-black/[0.08] text-[#1D1D1F]"
              }`}
            >
              <span
                className={`h-2 w-2 shrink-0 rounded-full ${
                  banner.kind === "error"
                    ? "bg-[#FF3B30]"
                    : banner.kind === "success"
                      ? "bg-[#34C759]"
                      : "bg-[#007AFF]"
                }`}
              />
              <span className="leading-snug">{banner.text}</span>
              <button
                onClick={clearBanner}
                className="ml-1 rounded-full p-1 text-[#86868B] transition hover:bg-black/[0.06] hover:text-[#1D1D1F]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        )}

        <div className="flex-1 overflow-y-auto px-8 py-7">
          <div className="mx-auto max-w-[920px]">
            {activeTab === "connect" && <ConnectServer />}
            {activeTab === "shield" && <ShieldDashboard />}
            {activeTab === "check" && <LeakCheck />}
            {activeTab === "templates" && <TemplateInspector />}
          </div>
        </div>
      </main>
    </div>
  );
}
