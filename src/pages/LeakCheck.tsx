import {
  AlertCircle,
  CheckCircle2,
  ExternalLink,
  Loader2,
  Radar,
  RefreshCw,
  XCircle,
} from "lucide-react";
import { api } from "../lib/tauri";
import { useAppStore } from "../store/useAppStore";

export function LeakCheck() {
  const { healthReport, checkingHealth, runHealthCheck, profile } =
    useAppStore();

  const activeIsp =
    profile?.isp_landing?.enabled && profile.isp_landing.server.trim()
      ? profile.isp_landing
      : null;

  const statusPill = (status: "pass" | "warn" | "fail") => {
    if (status === "pass") {
      return (
        <span className="inline-flex items-center gap-1 rounded-full bg-[#34C759]/12 px-2.5 py-0.5 text-[11.5px] font-medium text-[#1D6F34]">
          <CheckCircle2 className="h-3.5 w-3.5 text-[#34C759]" />
          正常
        </span>
      );
    }
    if (status === "warn") {
      return (
        <span className="inline-flex items-center gap-1 rounded-full bg-[#FF9500]/12 px-2.5 py-0.5 text-[11.5px] font-medium text-[#B25000]">
          <AlertCircle className="h-3.5 w-3.5 text-[#FF9500]" />
          注意
        </span>
      );
    }
    return (
      <span className="inline-flex items-center gap-1 rounded-full bg-[#FF3B30]/12 px-2.5 py-0.5 text-[11.5px] font-medium text-[#D70015]">
        <XCircle className="h-3.5 w-3.5 text-[#FF3B30]" />
        告警
      </span>
    );
  };

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-[24px] font-semibold tracking-[-0.028em] text-[#1D1D1F]">
          标准体检
        </h1>
        <p className="text-[13px] text-[#6E6E73]">
          起飞前确认出口纯净度、地区归属、WebRTC 与 DNS 零泄漏
        </p>
      </div>

      {/* Standard WebView Launcher Card */}
      <div className="apple-card rounded-[22px] p-6">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="text-[12px] font-medium text-[#007AFF]">
              权威环境复核 · 内置原生视窗
            </div>
            <h2 className="text-[18px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
              ip.net.coffee/claude 标准检测
            </h2>
            <p className="max-w-xl text-[12.5px] text-[#6E6E73]">
              通过内置原生 WebView 核验 IP 信任分、住宅/机房识别、Cloudflare
              出口、WebRTC 与 DNS 泄漏。
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => void api.openClaudeIpCheckWindow()}
              className="inline-flex items-center gap-2 rounded-full bg-[#007AFF] px-5 py-2.5 text-[13.5px] font-medium text-white shadow-[0_3px_12px_rgba(0,122,255,0.28)] transition hover:bg-[#0066D6]"
            >
              <Radar className="h-4 w-4" />
              打开检测视窗
            </button>
            <button
              onClick={() => void api.reloadClaudeIpCheckWindow()}
              className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-white px-3.5 py-2.5 text-[12.5px] font-medium text-[#1D1D1F] transition hover:bg-[#F5F5F7]"
            >
              <RefreshCw className="h-3.5 w-3.5 text-[#6E6E73]" />
              刷新
            </button>
            <button
              onClick={() =>
                void api.openExternalUrl("https://ip.net.coffee/claude/")
              }
              className="inline-flex items-center gap-1 rounded-full px-3 py-2.5 text-[12.5px] text-[#6E6E73] transition hover:bg-black/[0.04] hover:text-[#1D1D1F]"
            >
              <ExternalLink className="h-3.5 w-3.5" />
              浏览器打开
            </button>
          </div>
        </div>
      </div>

      {/* Native Probes Report */}
      <div className="apple-card overflow-hidden rounded-[22px]">
        <div className="flex flex-wrap items-center justify-between gap-4 border-b border-black/[0.06] px-6 py-4">
          <div>
            <h2 className="text-[15px] font-semibold text-[#1D1D1F]">
              本地原生快速自检
            </h2>
            <p className="mt-0.5 text-[12px] text-[#6E6E73]">
              核验出口锁定、防漂移回落、claude.ai Trace 地区与 IPv6 阻断
            </p>
          </div>

          <button
            onClick={() => void runHealthCheck()}
            disabled={checkingHealth}
            className="inline-flex items-center gap-1.5 rounded-full bg-[#F5F5F7] px-4 py-2 text-[12.5px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/10 disabled:opacity-50"
          >
            {checkingHealth ? (
              <>
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                检测中...
              </>
            ) : (
              <>
                <RefreshCw className="h-3.5 w-3.5" />
                立即自检
              </>
            )}
          </button>
        </div>

        {!healthReport ? (
          <div className="px-6 py-12 text-center text-[13px] text-[#86868B]">
            点击右上角「立即自检」，2 秒内完成全套只读防泄漏校验。
            {profile && activeIsp && (
              <p className="mt-1 font-mono text-[11.5px] text-[#AEAEB2]">
                比对基准：静态 ISP {activeIsp.server}
              </p>
            )}
          </div>
        ) : (
          <div className="space-y-5 p-6">
            <div className="grid gap-3 sm:grid-cols-4">
              <div className="rounded-[14px] bg-[#F5F5F7] p-3.5">
                <div className="text-[11px] text-[#86868B]">综合结果</div>
                <div className="mt-1.5">{statusPill(healthReport.overall)}</div>
              </div>
              <div className="rounded-[14px] bg-[#F5F5F7] p-3.5">
                <div className="text-[11px] text-[#86868B]">实测出口 IP</div>
                <div className="mt-1.5 font-mono text-[14px] font-semibold text-[#1D1D1F]">
                  {healthReport.detected_ipv4 ?? "不可达"}
                </div>
              </div>
              <div className="rounded-[14px] bg-[#F5F5F7] p-3.5">
                <div className="text-[11px] text-[#86868B]">
                  Claude 地区 / 节点
                </div>
                <div className="mt-1.5 font-mono text-[14px] font-semibold text-[#007AFF]">
                  {healthReport.cloudflare_loc ?? "-"} /{" "}
                  {healthReport.cloudflare_colo ?? "-"}
                </div>
              </div>
              <div className="rounded-[14px] bg-[#F5F5F7] p-3.5">
                <div className="text-[11px] text-[#86868B]">
                  {healthReport.isp_chained ? "预期静态 ISP" : "预期服务器"}
                </div>
                <div className="mt-1.5 font-mono text-[14px] font-semibold text-[#1D1D1F]">
                  {healthReport.expected_server_ip ?? "未绑定"}
                </div>
              </div>
            </div>

            <div className="divide-y divide-black/[0.06] rounded-[16px] border border-black/[0.06] bg-white">
              {healthReport.probes.map((probe) => (
                <div
                  key={probe.id}
                  className="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5"
                >
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span className="text-[13.5px] font-medium text-[#1D1D1F]">
                        {probe.name}
                      </span>
                      {statusPill(probe.status)}
                    </div>
                    <p className="text-[12px] text-[#6E6E73]">{probe.detail}</p>
                  </div>
                  {probe.latency_ms !== null && (
                    <span className="font-mono text-[11.5px] text-[#86868B]">
                      {probe.latency_ms} ms
                    </span>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
