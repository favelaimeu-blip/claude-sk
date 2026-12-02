import { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  ExternalLink,
  Eye,
  EyeOff,
  Loader2,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Upload,
  Wifi,
} from "lucide-react";
import {
  decodeProfileFromCskCode,
  encodeProfileToCskCode,
} from "../lib/cskCode";
import { parseIspProxyString } from "../lib/ispParser";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/useAppStore";
import type {
  IspLandingConfig,
  IspProtocol,
  IspScope,
  LocalVpnConfig,
} from "../types";

export function ConnectServer() {
  const {
    safety,
    profile,
    detectedVpn,
    detectingVpn,
    togglingShield,
    detectLocalVpn,
    setupLocalVpnIsp,
    importManualProfile,
    setActiveTab,
    unbindServer,
  } = useAppStore();

  // Only 1 required input: Static Residential ISP
  const [quickIspLine, setQuickIspLine] = useState("");
  const [ispScope, setIspScope] = useState<IspScope>("ai_only");
  const [showManualIspFields, setShowManualIspFields] = useState(false);
  const [manualIspServer, setManualIspServer] = useState("");
  const [manualIspPort, setManualIspPort] = useState("");
  const [manualIspUser, setManualIspUser] = useState("");
  const [manualIspPass, setManualIspPass] = useState("");
  const [showManualIspPass, setShowManualIspPass] = useState(false);

  // Optional manual local VPN port override
  const [showManualVpn, setShowManualVpn] = useState(false);
  const [customVpnHost, setCustomVpnHost] = useState("127.0.0.1");
  const [customVpnPort, setCustomVpnPort] = useState("7890");
  const [customVpnProto, setCustomVpnProto] = useState<IspProtocol>("socks5");

  // Collapsed csk:// sync code import
  const [showImport, setShowImport] = useState(false);
  const [cskInput, setCskInput] = useState("");
  const [importError, setImportError] = useState<string | null>(null);

  const [reconfiguring, setReconfiguring] = useState(false);
  const [copiedCode, setCopiedCode] = useState(false);

  useEffect(() => {
    if (detectedVpn?.detected && detectedVpn.kind === "local_proxy") {
      setCustomVpnHost(detectedVpn.host);
      setCustomVpnPort(String(detectedVpn.port));
      setCustomVpnProto(detectedVpn.protocol);
    }
  }, [detectedVpn]);

  const parsedQuickIsp = useMemo(
    () => parseIspProxyString(quickIspLine),
    [quickIspLine]
  );

  const quickIspConfigToSubmit: IspLandingConfig | null = useMemo(() => {
    if (!showManualIspFields && parsedQuickIsp) {
      return {
        enabled: true,
        protocol: parsedQuickIsp.protocol,
        explicit_protocol: parsedQuickIsp.explicitProtocol,
        server: parsedQuickIsp.server,
        port: parsedQuickIsp.port,
        username: parsedQuickIsp.username,
        password: parsedQuickIsp.password,
        scope: ispScope,
      };
    }
    const server = manualIspServer.trim();
    const port = Number(manualIspPort);
    if (server && port >= 1 && port <= 65535) {
      return {
        enabled: true,
        protocol: "socks5",
        explicit_protocol: false,
        server,
        port,
        username: manualIspUser.trim() || null,
        password: manualIspPass.trim() || null,
        scope: ispScope,
      };
    }
    return null;
  }, [
    showManualIspFields,
    parsedQuickIsp,
    ispScope,
    manualIspServer,
    manualIspPort,
    manualIspUser,
    manualIspPass,
  ]);

  const handleLocalVpnSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!quickIspConfigToSubmit) return;

    const customLocalVpn: LocalVpnConfig | null = showManualVpn
      ? {
          kind: "local_proxy",
          protocol: customVpnProto,
          host: customVpnHost.trim() || "127.0.0.1",
          port: Number(customVpnPort) || 7890,
          process_name: null,
          label: `本机 VPN (${customVpnHost.trim() || "127.0.0.1"}:${Number(customVpnPort) || 7890})`,
        }
      : null;

    setReconfiguring(false);
    await setupLocalVpnIsp(
      {
        isp_landing: quickIspConfigToSubmit,
        local_vpn: customLocalVpn,
        routing_mode: "rule",
        label: null,
      },
      true
    );
  };

  const handleCskImport = async (e: React.FormEvent) => {
    e.preventDefault();
    setImportError(null);
    const decoded = decodeProfileFromCskCode(cskInput);
    if (!decoded) {
      setImportError("无法识别此同步码，请确认以 csk://v1/ 开头并复制完整。");
      return;
    }
    await importManualProfile(decoded);
    setCskInput("");
    setShowImport(false);
  };

  const handleCopyCskCode = async () => {
    if (!profile) return;
    await navigator.clipboard.writeText(encodeProfileToCskCode(profile));
    setCopiedCode(true);
    setTimeout(() => setCopiedCode(false), 2000);
  };

  const activeIsp =
    profile?.isp_landing?.enabled && profile.isp_landing.server.trim()
      ? profile.isp_landing
      : null;

  // Already configured serene Apple summary card
  if (profile && !reconfiguring) {
    return (
      <div className="mx-auto max-w-[580px] space-y-6 pt-8">
        <div className="apple-card rounded-[24px] p-8 text-center">
          <div className="mx-auto mb-4 flex h-14 w-14 items-center justify-center rounded-[18px] bg-[#34C759]/12 text-[#248A3D]">
            <CheckCircle2 className="h-7 w-7" strokeWidth={1.9} />
          </div>
          <h1 className="text-[22px] font-semibold tracking-[-0.025em] text-[#1D1D1F]">
            {profile.label}
          </h1>
          <p className="mt-1 text-[13px] text-[#6E6E73]">
            {profile.relay_mode === "direct" ||
            profile.local_vpn?.kind === "direct"
              ? "已启用直连网络模式，Claude 流量已严格锁定至你的独享静态住宅 ISP"
              : "已自动串联本机 VPN，Claude 流量已严格锁定至你的独享静态住宅 ISP"}
          </p>

          {/* Clean Chain Visual */}
          <div className="mt-6 flex flex-wrap items-center justify-center gap-2 rounded-[16px] bg-[#F5F5F7] px-4 py-3 text-[12px]">
            <span className="rounded-full bg-white px-3 py-1 font-medium text-[#1D1D1F] shadow-2xs">
              本机
            </span>
            <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
            <span className="rounded-full bg-white px-3 py-1 font-mono text-[#007AFF] shadow-2xs">
              {profile.relay_mode === "direct" ||
              profile.local_vpn?.kind === "direct"
                ? "直连网络"
                : `本机 VPN · ${profile.server_ip}`}
            </span>
            {activeIsp && (
              <>
                <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
                <span className="rounded-full bg-[#34C759]/15 px-3 py-1 font-mono font-medium text-[#1D6F34]">
                  静态 ISP · {activeIsp.server} ({activeIsp.protocol.toUpperCase()})
                </span>
              </>
            )}
            <ArrowRight className="h-3.5 w-3.5 text-[#AEAEB2]" />
            <span className="rounded-full bg-white px-3 py-1 font-medium text-[#1D1D1F] shadow-2xs">
              Claude
            </span>
          </div>

          <div className="mt-7 flex flex-wrap items-center justify-center gap-3">
            <button
              onClick={() => setActiveTab("shield")}
              className="inline-flex items-center gap-2 rounded-full bg-[#007AFF] px-6 py-2.5 text-[14px] font-medium text-white shadow-[0_2px_10px_rgba(0,122,255,0.28)] transition hover:bg-[#0066D6]"
            >
              前往防泄漏护盾
              <ArrowRight className="h-4 w-4" />
            </button>

            <button
              onClick={() => void handleCopyCskCode()}
              className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-white px-4 py-2.5 text-[13px] font-medium text-[#1D1D1F] transition hover:bg-[#F5F5F7]"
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
          </div>
        </div>

        <div className="flex items-center justify-center gap-6 text-[12.5px] text-[#6E6E73]">
          <button
            onClick={() => setReconfiguring(true)}
            className="transition hover:text-[#007AFF]"
          >
            更换静态 ISP
          </button>
          <span className="text-[#D2D2D7]">|</span>
          <button
            onClick={() => void unbindServer()}
            className="transition hover:text-[#FF3B30]"
          >
            清除当前配置
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-[580px] space-y-6 pt-5 pb-10">
      {/* Apple Hero Heading */}
      <div className="text-center">
        <div className="mx-auto mb-3.5 flex h-14 w-14 items-center justify-center rounded-[18px] bg-gradient-to-b from-[#38A2FF] via-[#007AFF] to-[#3B49DF] shadow-[0_8px_22px_rgba(0,122,255,0.28)]">
          <ShieldCheck className="h-7 w-7 text-white" strokeWidth={1.9} />
        </div>
        <h1 className="text-[26px] font-semibold tracking-[-0.03em] text-[#1D1D1F]">
          填入静态 ISP，一键锁定纯净出口
        </h1>
        <p className="mt-1.5 text-[13.5px] text-[#6E6E73]">
          支持直连或自动借道本机已开启的 VPN 串联独享静态住宅 IP，自动识别代理协议
        </p>
      </div>

      <form onSubmit={handleLocalVpnSubmit} className="space-y-4">
        {/* Auto-Detected Local VPN / Direct Network Status Pill */}
        <div className="apple-card rounded-[18px] px-5 py-3.5">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div
                className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-[12px] ${
                  detectedVpn?.detected
                    ? "bg-[#34C759]/12 text-[#248A3D]"
                    : "bg-[#007AFF]/10 text-[#007AFF]"
                }`}
              >
                <Wifi className="h-4.5 w-4.5" />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2 text-[13px] font-medium text-[#1D1D1F]">
                  <span>前置网络通道</span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10.5px] font-medium ${
                      detectedVpn?.detected
                        ? "bg-[#34C759]/12 text-[#1D6F34]"
                        : "bg-[#007AFF]/10 text-[#007AFF]"
                    }`}
                  >
                    {detectedVpn?.detected
                      ? "已识别本机 VPN"
                      : detectingVpn
                        ? "检测中"
                        : "直连模式就绪"}
                  </span>
                </div>
                <p className="mt-0.5 truncate text-[12px] text-[#6E6E73]">
                  {detectedVpn?.detail ?? "正在自动扫描本机网络与前置代理..."}
                </p>
              </div>
            </div>

            <button
              type="button"
              onClick={() => void detectLocalVpn()}
              disabled={detectingVpn}
              className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#F5F5F7] px-3 py-1.5 text-[12px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/10 disabled:opacity-50"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${detectingVpn ? "animate-spin" : ""}`}
              />
              重新检测
            </button>
          </div>

          {/* Optional manual VPN port override */}
          <div className="mt-2.5 border-t border-black/[0.05] pt-2">
            <button
              type="button"
              onClick={() => setShowManualVpn((v) => !v)}
              className="inline-flex items-center gap-1 text-[11.5px] text-[#86868B] transition hover:text-[#1D1D1F]"
            >
              {showManualVpn ? (
                <ChevronDown className="h-3.5 w-3.5" />
              ) : (
                <ChevronRight className="h-3.5 w-3.5" />
              )}
              手动指定本机 VPN 端口（自动识别正常时无需修改）
            </button>

            {showManualVpn && (
              <div className="mt-2.5 grid gap-2.5 sm:grid-cols-3">
                <div>
                  <label className="mb-1 block text-[11px] text-[#6E6E73]">
                    地址
                  </label>
                  <input
                    value={customVpnHost}
                    onChange={(e) => setCustomVpnHost(e.target.value)}
                    className="w-full rounded-[9px] border border-black/[0.08] bg-[#F9F9FB] px-2.5 py-1.5 font-mono text-[12px] outline-none focus:border-[#007AFF] focus:bg-white"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#6E6E73]">
                    端口
                  </label>
                  <input
                    type="number"
                    value={customVpnPort}
                    onChange={(e) => setCustomVpnPort(e.target.value)}
                    className="w-full rounded-[9px] border border-black/[0.08] bg-[#F9F9FB] px-2.5 py-1.5 font-mono text-[12px] outline-none focus:border-[#007AFF] focus:bg-white"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#6E6E73]">
                    协议
                  </label>
                  <select
                    value={customVpnProto}
                    onChange={(e) =>
                      setCustomVpnProto(e.target.value as IspProtocol)
                    }
                    className="w-full rounded-[9px] border border-black/[0.08] bg-[#F9F9FB] px-2.5 py-1.5 text-[12px] outline-none focus:border-[#007AFF] focus:bg-white"
                  >
                    <option value="socks5">SOCKS5</option>
                    <option value="http">HTTP</option>
                  </select>
                </div>
              </div>
            )}
          </div>
        </div>

        {/* ONLY REQUIRED INPUT: Static Residential ISP */}
        <div className="apple-card divide-y divide-black/[0.06] overflow-hidden rounded-[20px]">
          <div className="px-5 py-4">
            <div className="mb-2 flex items-center justify-between gap-2">
              <label className="text-[13.5px] font-medium text-[#1D1D1F]">
                静态住宅 ISP 信息
              </label>
              <button
                type="button"
                onClick={() => {
                  if (!showManualIspFields && parsedQuickIsp) {
                    setManualIspServer(parsedQuickIsp.server);
                    setManualIspPort(String(parsedQuickIsp.port));
                    setManualIspUser(parsedQuickIsp.username ?? "");
                    setManualIspPass(parsedQuickIsp.password ?? "");
                  }
                  setShowManualIspFields((v) => !v);
                }}
                className="text-[12px] font-medium text-[#007AFF] hover:underline"
              >
                {showManualIspFields ? "切回一行快速粘贴" : "展开分项填写"}
              </button>
            </div>

            {!showManualIspFields ? (
              <>
                <input
                  value={quickIspLine}
                  onChange={(e) => setQuickIspLine(e.target.value)}
                  placeholder="请粘贴ISP的IP地址:端口:用户名:密码"
                  className="w-full rounded-[12px] border border-black/[0.08] bg-[#F9F9FB] px-3.5 py-3 font-mono text-[13.5px] text-[#1D1D1F] placeholder-[#AEAEB2] outline-none transition focus:border-[#007AFF] focus:bg-white focus:ring-2 focus:ring-[#007AFF]/15"
                />
                {parsedQuickIsp ? (
                  <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 rounded-[11px] bg-[#34C759]/10 px-3 py-2 text-[12px] text-[#1D6F34]">
                    <span className="inline-flex items-center gap-1.5 font-mono">
                      <Sparkles className="h-3.5 w-3.5 text-[#248A3D]" />
                      已识别：{parsedQuickIsp.server}:{parsedQuickIsp.port}
                      {parsedQuickIsp.username ? " · 含账密" : ""}
                    </span>
                    <span className="text-[11px] text-[#248A3D]">
                      {parsedQuickIsp.explicitProtocol
                        ? `协议：${parsedQuickIsp.protocol.toUpperCase()}`
                        : "启动时自动探测 HTTP / SOCKS5"}
                    </span>
                  </div>
                ) : quickIspLine.trim() ? (
                  <p className="mt-2 text-[12px] text-[#FF3B30]">
                    格式暂未识别，请按「IP地址:端口:用户名:密码」完整粘贴
                  </p>
                ) : (
                  <p className="mt-2 text-[11.5px] text-[#86868B]">
                    支持直接复制代理商提供的连接字符串，程序将自动探测并匹配
                    HTTP / SOCKS5 协议
                  </p>
                )}
              </>
            ) : (
              <div className="space-y-2.5 pt-1">
                <div className="grid gap-2.5 sm:grid-cols-3">
                  <div className="sm:col-span-2">
                    <label className="mb-1 block text-[11px] text-[#6E6E73]">
                      ISP IP / 主机
                    </label>
                    <input
                      value={manualIspServer}
                      onChange={(e) => setManualIspServer(e.target.value)}
                      placeholder="IP 地址或主机名"
                      className="w-full rounded-[10px] border border-black/[0.08] bg-[#F9F9FB] px-3 py-2 font-mono text-[13px] outline-none focus:border-[#007AFF] focus:bg-white"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-[11px] text-[#6E6E73]">
                      端口
                    </label>
                    <input
                      type="number"
                      value={manualIspPort}
                      onChange={(e) => setManualIspPort(e.target.value)}
                      placeholder="端口号"
                      className="w-full rounded-[10px] border border-black/[0.08] bg-[#F9F9FB] px-3 py-2 font-mono text-[13px] outline-none focus:border-[#007AFF] focus:bg-white"
                    />
                  </div>
                </div>
                <div className="grid gap-2.5 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-[11px] text-[#6E6E73]">
                      用户名
                    </label>
                    <input
                      value={manualIspUser}
                      onChange={(e) => setManualIspUser(e.target.value)}
                      placeholder="代理用户名"
                      className="w-full rounded-[10px] border border-black/[0.08] bg-[#F9F9FB] px-3 py-2 font-mono text-[13px] outline-none focus:border-[#007AFF] focus:bg-white"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-[11px] text-[#6E6E73]">
                      密码
                    </label>
                    <div className="relative">
                      <input
                        type={showManualIspPass ? "text" : "password"}
                        value={manualIspPass}
                        onChange={(e) => setManualIspPass(e.target.value)}
                        placeholder="代理密码"
                        className="w-full rounded-[10px] border border-black/[0.08] bg-[#F9F9FB] py-2 pr-8 pl-3 font-mono text-[13px] outline-none focus:border-[#007AFF] focus:bg-white"
                      />
                      <button
                        type="button"
                        onClick={() => setShowManualIspPass((v) => !v)}
                        className="absolute top-1/2 right-2 -translate-y-1/2 text-[#86868B] hover:text-[#1D1D1F]"
                      >
                        {showManualIspPass ? (
                          <EyeOff className="h-3.5 w-3.5" />
                        ) : (
                          <Eye className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  </div>
                </div>
              </div>
            )}

            <div className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-[10px] bg-[#F5F5F7]/80 px-3 py-2 text-[11.5px] text-[#6E6E73]">
              <span>
                还没有独享静态住宅 ISP？支持任意标准 HTTP / SOCKS5 代理，也可参考实测兼容的 IPRoyal
              </span>
              <button
                type="button"
                onClick={() =>
                  void api.openExternalUrl("https://iproyal.cn/?r=1662697")
                }
                className="inline-flex shrink-0 items-center gap-1 font-medium text-[#007AFF] hover:underline"
              >
                前往 IPRoyal（邀请链接）
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>
          </div>

          {/* Scope Pill */}
          <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3.5">
            <div>
              <div className="text-[13px] font-medium text-[#1D1D1F]">
                静态 ISP 保护范围
              </div>
              <div className="text-[11px] text-[#86868B]">
                推荐「仅 Claude/AI」，其余日常外网走原有 VPN，大幅节省 ISP 流量
              </div>
            </div>
            <div className="inline-flex rounded-[9px] bg-[#E5E5EA]/85 p-0.5 text-[12px]">
              <button
                type="button"
                onClick={() => setIspScope("ai_only")}
                className={`rounded-[7px] px-3 py-1 font-medium transition-all ${
                  ispScope === "ai_only"
                    ? "bg-white text-[#1D1D1F] shadow-[0_1px_2px_rgba(0,0,0,0.1)]"
                    : "text-[#6E6E73] hover:text-[#1D1D1F]"
                }`}
              >
                仅 Claude/AI（省流量）
              </button>
              <button
                type="button"
                onClick={() => setIspScope("all_overseas")}
                className={`rounded-[7px] px-3 py-1 font-medium transition-all ${
                  ispScope === "all_overseas"
                    ? "bg-white text-[#1D1D1F] shadow-[0_1px_2px_rgba(0,0,0,0.1)]"
                    : "text-[#6E6E73] hover:text-[#1D1D1F]"
                }`}
              >
                全部海外
              </button>
            </div>
          </div>
        </div>

        {/* Primary Single-Click Apple CTA */}
        <button
          type="submit"
          disabled={togglingShield || !quickIspConfigToSubmit}
          className="flex w-full items-center justify-center gap-2 rounded-[14px] bg-[#007AFF] py-3.5 text-[15px] font-medium text-white shadow-[0_4px_14px_rgba(0,122,255,0.28)] transition hover:bg-[#0066D6] active:scale-[0.995] disabled:cursor-not-allowed disabled:opacity-45"
        >
          {togglingShield ? (
            <>
              <Loader2 className="h-4.5 w-4.5 animate-spin" />
              正在自动识别协议并开启护盾...
            </>
          ) : safety?.safe_mode ? (
            <>
              保存静态 ISP 并预览规则
              <ArrowRight className="h-4 w-4" />
            </>
          ) : (
            <>
              保存并开启防泄漏护盾
              <ArrowRight className="h-4 w-4" />
            </>
          )}
        </button>

        {reconfiguring && profile && (
          <div className="text-center">
            <button
              type="button"
              onClick={() => setReconfiguring(false)}
              className="text-[12.5px] text-[#6E6E73] hover:text-[#1D1D1F]"
            >
              取消修改，返回当前配置
            </button>
          </div>
        )}
      </form>

      {/* Collapsed csk:// Sync Code Import */}
      <div className="flex justify-center">
        <button
          type="button"
          onClick={() => setShowImport((v) => !v)}
          className="inline-flex items-center gap-1.5 text-[12.5px] text-[#6E6E73] transition hover:text-[#007AFF]"
        >
          <Upload className="h-3.5 w-3.5" />
          已有另一台电脑的 csk:// 同步码？点此导入
        </button>
      </div>

      {showImport && (
        <form
          onSubmit={handleCskImport}
          className="apple-card space-y-3 rounded-[18px] p-5"
        >
          <div className="text-[13px] font-medium text-[#1D1D1F]">
            粘贴 <span className="font-mono text-[#007AFF]">csk://v1/...</span>{" "}
            同步码
          </div>
          <textarea
            rows={2}
            value={cskInput}
            onChange={(e) => {
              setCskInput(e.target.value);
              setImportError(null);
            }}
            placeholder="将另一台电脑上复制的同步码粘到这里，自动同步全部配置"
            className="w-full rounded-[10px] border border-black/[0.08] bg-[#F9F9FB] px-3 py-2 font-mono text-[12px] outline-none focus:border-[#007AFF] focus:bg-white"
          />
          {importError && (
            <p className="text-[12px] text-[#FF3B30]">{importError}</p>
          )}
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowImport(false)}
              className="rounded-full px-4 py-1.5 text-[12.5px] text-[#6E6E73] hover:bg-black/[0.04]"
            >
              取消
            </button>
            <button
              type="submit"
              className="rounded-full bg-[#007AFF] px-4 py-1.5 text-[12.5px] font-medium text-white hover:bg-[#0066D6]"
            >
              立即导入
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
