import { useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  Check,
  Clock,
  Copy,
  FileCode2,
  Globe,
  Link2,
  Loader2,
  Lock,
  Radar,
  RefreshCw,
  RotateCcw,
  Save,
  Shield,
  ShieldCheck,
  Terminal,
  Wifi,
} from "lucide-react";
import { IspLandingForm } from "../components/IspLandingForm";
import { encodeProfileToCskCode } from "../lib/cskCode";
import { createDefaultIspConfig } from "../lib/ispParser";
import { useAppStore } from "../store/useAppStore";
import type { IspLandingConfig } from "../types";

export function ShieldDashboard() {
  const {
    safety,
    profile,
    shield,
    envGuard,
    portProbe,
    togglingShield,
    updatingEnvGuard,
    setRoutingMode,
    toggleShield,
    emergencyRestore,
    applyEnvGuardNow,
    restoreEnvGuard,
    probeCurrentServerPort,
    updateIspLanding,
    setActiveTab,
  } = useAppStore();

  const [editingIsp, setEditingIsp] = useState(false);
  const [copiedCode, setCopiedCode] = useState(false);
  const [copiedCliProxy, setCopiedCliProxy] = useState(false);
  const [ispDraft, setIspDraft] = useState<IspLandingConfig>(
    () => profile?.isp_landing ?? createDefaultIspConfig()
  );

  const isSafeMode = safety?.safe_mode ?? true;
  const routingMode = shield?.routing_mode ?? profile?.routing_mode ?? "rule";
  const isActive = shield?.shield_active ?? false;

  if (!profile) {
    return (
      <div className="mx-auto max-w-[540px] pt-14 text-center">
        <div className="apple-card rounded-[24px] p-10">
          <div className="mx-auto mb-4 flex h-14 w-14 items-center justify-center rounded-[18px] bg-[#F5F5F7] text-[#86868B]">
            <Shield className="h-7 w-7" strokeWidth={1.7} />
          </div>
          <h2 className="text-[19px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
            尚未填写静态 ISP 信息
          </h2>
          <p className="mt-1.5 text-[13px] text-[#6E6E73]">
            在「快速配置」粘贴你的静态住宅 ISP，自动借道本机 VPN 即可一键开启防泄漏护盾。
          </p>
          <button
            onClick={() => setActiveTab("connect")}
            className="mt-6 rounded-full bg-[#007AFF] px-6 py-2.5 text-[13.5px] font-medium text-white shadow-[0_2px_10px_rgba(0,122,255,0.28)] transition hover:bg-[#0066D6]"
          >
            前往快速配置
          </button>
        </div>
      </div>
    );
  }

  const activeIsp =
    profile.isp_landing?.enabled && profile.isp_landing.server.trim()
      ? profile.isp_landing
      : null;

  const openIspEditor = () => {
    setIspDraft(
      profile.isp_landing ?? { ...createDefaultIspConfig(), enabled: true }
    );
    setEditingIsp(true);
  };

  const handleSaveIsp = async () => {
    if (!ispDraft.server.trim() || !ispDraft.port) return;
    await updateIspLanding({ ...ispDraft, enabled: true });
    setEditingIsp(false);
  };

  const handleCopyCliProxy = async () => {
    const cmd =
      safety?.os === "windows"
        ? "$env:HTTP_PROXY='http://127.0.0.1:17890'; $env:HTTPS_PROXY='http://127.0.0.1:17890'"
        : "export HTTP_PROXY=http://127.0.0.1:17890 HTTPS_PROXY=http://127.0.0.1:17890";
    await navigator.clipboard.writeText(cmd);
    setCopiedCliProxy(true);
    setTimeout(() => setCopiedCliProxy(false), 1800);
  };

  return (
    <div className="space-y-5">
      {/* Page Title */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-[24px] font-semibold tracking-[-0.028em] text-[#1D1D1F]">
            防泄漏护盾
          </h1>
          <p className="text-[13px] text-[#6E6E73]">
            {profile.label} ·{" "}
            {safety?.os === "macos"
              ? "关闭窗口自动转入顶部菜单栏后台继续防护"
              : "关闭窗口自动转入系统托盘后台继续防护"}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => {
              void navigator.clipboard.writeText(encodeProfileToCskCode(profile));
              setCopiedCode(true);
              setTimeout(() => setCopiedCode(false), 1800);
            }}
            className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#1D1D1F] shadow-2xs transition hover:bg-[#F9F9FB]"
          >
            {copiedCode ? (
              <>
                <Check className="h-3.5 w-3.5 text-[#34C759]" />
                已复制同步码
              </>
            ) : (
              <>
                <Copy className="h-3.5 w-3.5 text-[#6E6E73]" />
                复制同步码
              </>
            )}
          </button>

          <button
            onClick={() => void emergencyRestore()}
            disabled={togglingShield}
            className="inline-flex items-center gap-1.5 rounded-full border border-[#FF3B30]/20 bg-[#FF3B30]/[0.07] px-3.5 py-1.5 text-[12px] font-medium text-[#D70015] transition hover:bg-[#FF3B30]/12"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            紧急恢复网络
          </button>
        </div>
      </div>

      {/* Hero Shield Card */}
      <div className="apple-card rounded-[22px] p-6">
        <div className="flex flex-wrap items-center justify-between gap-5">
          <div className="flex items-center gap-4">
            <div
              className={`flex h-16 w-16 items-center justify-center rounded-[20px] transition-all ${
                isActive
                  ? "bg-gradient-to-b from-[#4CD964] to-[#28CD41] text-white shadow-[0_6px_20px_rgba(52,199,89,0.32)]"
                  : isSafeMode
                    ? "bg-[#FF9500]/12 text-[#FF9500]"
                    : "bg-[#F5F5F7] text-[#86868B]"
              }`}
            >
              {isActive ? (
                <ShieldCheck className="h-8 w-8" strokeWidth={1.9} />
              ) : isSafeMode ? (
                <Lock className="h-7 w-7" strokeWidth={1.9} />
              ) : (
                <Shield className="h-8 w-8" strokeWidth={1.8} />
              )}
            </div>

            <div>
              <div className="flex items-center gap-2">
                <span className="text-[19px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
                  {isActive
                    ? "护盾已开启"
                    : isSafeMode
                      ? "安全只读模式"
                      : "护盾已就绪"}
                </span>
                <span
                  className={`rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                    isActive
                      ? "bg-[#34C759]/15 text-[#248A3D]"
                      : isSafeMode
                        ? "bg-[#FF9500]/15 text-[#B25000]"
                        : "bg-black/[0.05] text-[#6E6E73]"
                  }`}
                >
                  {isActive ? "实时防护中" : isSafeMode ? "只读锁定" : "待启动"}
                </span>
              </div>
              <p className="mt-1 font-mono text-[13px] text-[#6E6E73]">
                预期 Claude 落地 IP：
                <span className="font-medium text-[#1D1D1F]">
                  {activeIsp ? activeIsp.server : "未配置"}
                </span>
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3">
            <button
              onClick={() => setActiveTab("check")}
              className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-[#F5F5F7] px-4 py-2.5 text-[13px] font-medium text-[#1D1D1F] transition hover:bg-[#EBEBF0]"
            >
              <Radar className="h-4 w-4 text-[#007AFF]" />
              标准体检
            </button>

            <button
              disabled={togglingShield || isSafeMode}
              onClick={() => void toggleShield(!isActive)}
              className={`inline-flex items-center gap-2 rounded-full px-6 py-2.5 text-[13.5px] font-medium transition disabled:cursor-not-allowed disabled:opacity-45 ${
                isActive
                  ? "bg-[#F5F5F7] text-[#D70015] hover:bg-[#FF3B30]/10"
                  : "bg-[#007AFF] text-white shadow-[0_3px_12px_rgba(0,122,255,0.28)] hover:bg-[#0066D6]"
              }`}
            >
              {togglingShield && <Loader2 className="h-4 w-4 animate-spin" />}
              {isActive ? "关闭护盾" : "开启护盾"}
            </button>
          </div>
        </div>

        {/* Visual 2-Hop Chain Pill Bar */}
        <div className="mt-5 flex flex-wrap items-center justify-between gap-3 rounded-[16px] bg-[#F5F5F7] px-4 py-3">
          <div className="flex flex-wrap items-center gap-2 text-[12px]">
            <span className="rounded-full bg-white px-3 py-1 font-medium text-[#1D1D1F] shadow-2xs">
              本机
            </span>
            <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
            <span className="rounded-full bg-white px-3 py-1 font-mono text-[#007AFF] shadow-2xs">
              {profile.relay_mode === "direct" ||
              profile.local_vpn?.kind === "direct"
                ? "直连网络"
                : `本机 VPN · ${shield?.local_vpn_target ?? profile.server_ip}`}
            </span>
            <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
            {activeIsp && (
              <span className="rounded-full bg-[#34C759]/15 px-3 py-1 font-mono font-medium text-[#1D6F34]">
                静态 ISP · {activeIsp.server}:{activeIsp.port} (
                {activeIsp.protocol.toUpperCase()})
              </span>
            )}
            <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
            <span className="rounded-full bg-white px-3 py-1 font-medium text-[#1D1D1F] shadow-2xs">
              Claude
            </span>
          </div>

          <button
            onClick={openIspEditor}
            className="inline-flex items-center gap-1 text-[12px] font-medium text-[#007AFF] hover:underline"
          >
            <Link2 className="h-3.5 w-3.5" />
            更换 ISP
          </button>
        </div>

        {editingIsp && (
          <div className="mt-4 space-y-3">
            <IspLandingForm value={ispDraft} onChange={setIspDraft} />
            <div className="flex justify-end gap-2">
              <button
                onClick={() => setEditingIsp(false)}
                className="rounded-full px-4 py-1.5 text-[12.5px] text-[#6E6E73] hover:bg-black/[0.04]"
              >
                取消
              </button>
              <button
                onClick={() => void handleSaveIsp()}
                className="inline-flex items-center gap-1.5 rounded-full bg-[#007AFF] px-4 py-1.5 text-[12.5px] font-medium text-white hover:bg-[#0066D6]"
              >
                <Save className="h-3.5 w-3.5" />
                保存并自动识别协议
              </button>
            </div>
          </div>
        )}

        {isSafeMode && (
          <div className="mt-4 flex items-start gap-2.5 rounded-[14px] bg-[#FF9500]/10 p-3.5 text-[12px] text-[#9A5700]">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[#FF9500]" />
            <div>
              <span className="font-medium">只读保护已启用：</span>
              {safety?.reason}
            </div>
          </div>
        )}
      </div>

      {/* Grouped Settings Card: Routing Mode & CLI Helper */}
      <div className="apple-card divide-y divide-black/[0.06] overflow-hidden rounded-[20px]">
        <div className="flex flex-wrap items-center justify-between gap-4 px-5 py-4">
          <div>
            <div className="text-[14px] font-medium text-[#1D1D1F]">
              流量分流模式
            </div>
            <div className="mt-0.5 text-[12px] text-[#6E6E73]">
              {routingMode === "rule"
                ? "规则模式：国内与苹果直连，Claude 严锁静态 ISP，普通海外走本机 VPN（不耗 ISP 流量）"
                : "全局严格模式：除局域网外，全部外部连接强制走独享静态 ISP 出口"}
            </div>
          </div>

          <div className="inline-flex rounded-[10px] bg-[#E5E5EA]/85 p-0.5 text-[12.5px]">
            <button
              onClick={() => void setRoutingMode("rule")}
              className={`rounded-[8px] px-4 py-1.5 font-medium transition-all ${
                routingMode === "rule"
                  ? "bg-white text-[#1D1D1F] shadow-[0_1px_3px_rgba(0,0,0,0.1)]"
                  : "text-[#6E6E73] hover:text-[#1D1D1F]"
              }`}
            >
              规则模式
            </button>
            <button
              onClick={() => void setRoutingMode("global")}
              className={`rounded-[8px] px-4 py-1.5 font-medium transition-all ${
                routingMode === "global"
                  ? "bg-white text-[#1D1D1F] shadow-[0_1px_3px_rgba(0,0,0,0.1)]"
                  : "text-[#6E6E73] hover:text-[#1D1D1F]"
              }`}
            >
              全局严格
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3.5 text-[13px]">
          <div className="flex items-center gap-2 text-[#6E6E73]">
            <Terminal className="h-3.5 w-3.5" />
            <span>Claude Code 终端代理变量</span>
          </div>
          <button
            onClick={() => void handleCopyCliProxy()}
            className="inline-flex items-center gap-1.5 rounded-full bg-[#F5F5F7] px-3 py-1 text-[12px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/10"
          >
            {copiedCliProxy ? (
              <>
                <Check className="h-3.5 w-3.5 text-[#34C759]" />
                已复制命令
              </>
            ) : (
              <>
                <Copy className="h-3.5 w-3.5" />
                复制 HTTPS_PROXY=127.0.0.1:17890
              </>
            )}
          </button>
        </div>

        <div className="flex items-center justify-between px-5 py-3.5 text-[13px]">
          <span className="text-[#6E6E73]">规则透明度审查</span>
          <button
            onClick={() => setActiveTab("templates")}
            className="inline-flex items-center gap-1 font-medium text-[#007AFF] hover:underline"
          >
            <FileCode2 className="h-3.5 w-3.5" />
            查看生成的 mihomo 分流规则
          </button>
        </div>
      </div>

      {/* 3 Calm Status Cards */}
      <div className="grid gap-4 md:grid-cols-3">
        <div className="apple-card rounded-[18px] p-4">
          <div className="flex items-center justify-between text-[12px] text-[#6E6E73]">
            <span>前置网络通道</span>
            <Wifi className="h-4 w-4 text-[#007AFF]" />
          </div>
          <div className="mt-3 space-y-1.5 text-[12.5px]">
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">通道模式</span>
              <span className="font-mono text-[#1D1D1F]">
                {profile.local_vpn?.kind === "direct"
                  ? "直连网络"
                  : profile.local_vpn?.kind === "tun_passthrough"
                    ? "全局 VPN 网卡"
                    : profile.local_vpn
                      ? `${profile.local_vpn.host}:${profile.local_vpn.port}`
                      : profile.server_ip}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">识别协议</span>
              <span className="font-mono uppercase text-[#1D1D1F]">
                {profile.local_vpn?.kind === "direct"
                  ? "DIRECT"
                  : profile.local_vpn?.kind === "tun_passthrough"
                    ? "TUN"
                    : (profile.local_vpn?.protocol ?? "auto")}
              </span>
            </div>
          </div>
          {profile.local_vpn?.kind === "local_proxy" ? (
            <button
              onClick={() => void probeCurrentServerPort()}
              className="mt-3 w-full rounded-[10px] bg-[#F5F5F7] py-1.5 text-[12px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/10"
            >
              测试前置代理端口
            </button>
          ) : (
            <div className="mt-3 w-full rounded-[10px] bg-[#F5F5F7] py-1.5 text-center text-[11.5px] text-[#86868B]">
              {profile.local_vpn?.kind === "direct"
                ? "直连静态 ISP（无前置代理）"
                : "通过系统 VPN 虚拟网卡出站"}
            </div>
          )}
          {portProbe && (
            <p
              className={`mt-2 text-[11.5px] ${
                portProbe.reachable ? "text-[#248A3D]" : "text-[#B25000]"
              }`}
            >
              {portProbe.reachable
                ? `畅通（${portProbe.latency_ms ?? 0} ms）`
                : portProbe.error}
            </p>
          )}
        </div>

        <div className="apple-card rounded-[18px] p-4">
          <div className="flex items-center justify-between text-[12px] text-[#6E6E73]">
            <span>内置 mihomo 内核</span>
            <Activity className="h-4 w-4 text-[#34C759]" />
          </div>
          <div className="mt-3 space-y-1.5 text-[12.5px]">
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">内核文件</span>
              <span
                className={
                  safety?.mihomo_binary_found
                    ? "font-medium text-[#248A3D]"
                    : "text-[#B25000]"
                }
              >
                {safety?.mihomo_binary_found ? "已就绪" : "缺失"}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">进程状态</span>
              <span className="text-[#1D1D1F]">
                {shield?.mihomo_running ? "运行中" : "待命"}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">护盾端口</span>
              <span className="font-mono text-[#6E6E73]">17890 / 19090</span>
            </div>
          </div>
        </div>

        <div className="apple-card rounded-[18px] p-4">
          <div className="flex items-center justify-between text-[12px] text-[#6E6E73]">
            <span>系统代理与后台常驻</span>
            <Shield className="h-4 w-4 text-[#5856D6]" />
          </div>
          <div className="mt-3 space-y-1.5 text-[12.5px]">
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">接管地址</span>
              <span className="font-mono text-[#1D1D1F]">127.0.0.1:17890</span>
            </div>
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">接管状态</span>
              <span
                className={
                  shield?.sysproxy_active
                    ? "font-medium text-[#248A3D]"
                    : "text-[#86868B]"
                }
              >
                {shield?.sysproxy_active ? "已接管" : "未开启"}
              </span>
            </div>
            <div className="flex justify-between">
              <span className="text-[#6E6E73]">关闭窗口行为</span>
              <span className="text-[#1D1D1F]">
                {safety?.os === "macos" ? "菜单栏后台运行" : "托盘后台运行"}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* Environment Hardening Card: Browser WebRTC + Auto ISP Geo Timezone */}
      <div className="apple-card rounded-[20px] p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-[10px] bg-[#007AFF]/10 text-[#007AFF]">
              <Globe className="h-4 w-4" />
            </div>
            <div>
              <div className="text-[13.5px] font-semibold tracking-[-0.015em] text-[#1D1D1F]">
                环境防泄漏加固 · 浏览器 WebRTC &amp; ISP 归属地时区
              </div>
              <p className="text-[11.5px] text-[#6E6E73]">
                保存 ISP 时自动封堵浏览器非代理 UDP 泄漏，并同步系统时区至 ISP 所在地区（默认兜底 America/Los_Angeles）；点击「还原环境」或「紧急恢复网络」可随时无痕还原。
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={() => void applyEnvGuardNow()}
              disabled={updatingEnvGuard || isSafeMode}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#F5F5F7] px-3 py-1.5 text-[12px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/10 disabled:opacity-50"
            >
              {updatingEnvGuard ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <RefreshCw className="h-3.5 w-3.5" />
              )}
              同步时区与 WebRTC
            </button>
            {envGuard?.has_backup && (
              <button
                onClick={() => void restoreEnvGuard()}
                disabled={updatingEnvGuard || isSafeMode}
                className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-white px-3 py-1.5 text-[12px] font-medium text-[#1D1D1F] transition hover:bg-[#F5F5F7] disabled:opacity-50"
              >
                <RotateCcw className="h-3.5 w-3.5 text-[#6E6E73]" />
                还原原时区与 WebRTC
              </button>
            )}
          </div>
        </div>

        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <div className="rounded-[14px] bg-[#F5F5F7] px-3.5 py-3 text-[12px]">
            <div className="flex items-center justify-between">
              <span className="text-[#6E6E73]">浏览器 WebRTC 防泄漏</span>
              <span
                className={
                  envGuard?.webrtc_protected
                    ? "font-medium text-[#248A3D]"
                    : "text-[#86868B]"
                }
              >
                {envGuard?.webrtc_protected ? "已锁定（disable_non_proxied_udp）" : "待同步"}
              </span>
            </div>
            <div className="mt-1.5 font-mono text-[11px] text-[#6E6E73]">
              {envGuard?.webrtc_browsers?.length
                ? `已生效策略：${envGuard.webrtc_browsers.join(" / ")}（已开浏览器重启一次即可生效）`
                : "覆盖 Chrome / Edge / Brave（macOS 含 Arc）"}
            </div>
          </div>

          <div className="rounded-[14px] bg-[#F5F5F7] px-3.5 py-3 text-[12px]">
            <div className="flex items-center justify-between">
              <span className="inline-flex items-center gap-1 text-[#6E6E73]">
                <Clock className="h-3.5 w-3.5" />
                当前系统时区
              </span>
              <span
                className={
                  envGuard?.timezone_synced
                    ? "font-mono font-medium text-[#248A3D]"
                    : "font-mono text-[#1D1D1F]"
                }
              >
                {envGuard?.current_timezone || "检测中..."}
              </span>
            </div>
            <div className="mt-1.5 font-mono text-[11px] text-[#6E6E73]">
              {envGuard?.original_timezone
                ? `已备份原时区：${envGuard.original_timezone}${envGuard.target_timezone ? ` → 目标：${envGuard.target_timezone}` : ""}`
                : "保存静态 ISP 后将自动备份当前时区并同步为 ISP 归属地时区"}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
