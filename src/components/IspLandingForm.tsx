import { useState } from "react";
import { ClipboardPaste, Sparkles } from "lucide-react";
import { parseIspProxyString } from "../lib/ispParser";
import type { IspLandingConfig, IspScope } from "../types";

interface Props {
  value: IspLandingConfig;
  onChange: (next: IspLandingConfig) => void;
  compact?: boolean;
}

export function IspLandingForm({ value, onChange }: Props) {
  const [quickInput, setQuickInput] = useState("");
  const [parseFeedback, setParseFeedback] = useState<string | null>(null);

  const handleParse = () => {
    const parsed = parseIspProxyString(quickInput);
    if (!parsed) {
      setParseFeedback("未识别到格式，请粘贴 ISP 的 IP地址:端口:用户名:密码");
      return;
    }
    onChange({
      ...value,
      enabled: true,
      protocol: parsed.protocol,
      explicit_protocol: parsed.explicitProtocol,
      server: parsed.server,
      port: parsed.port,
      username: parsed.username,
      password: parsed.password,
    });
    setParseFeedback(
      `已提取：${parsed.server}:${parsed.port}（保存时将自动识别代理协议）`
    );
    setQuickInput("");
  };

  return (
    <div className="rounded-[16px] border border-black/[0.06] bg-[#F9F9FB] p-4">
      <div className="space-y-3.5">
        <div>
          <div className="text-[13px] font-medium text-[#1D1D1F]">
            静态住宅 ISP 配置
          </div>
          <div className="text-[11.5px] text-[#86868B]">
            支持直连或自动串联本机前置代理，保存时自动识别 HTTP / SOCKS5 协议
          </div>
        </div>

        {/* One-line smart paste */}
        <div>
          <div className="mb-1.5 flex items-center gap-1 text-[11.5px] font-medium text-[#007AFF]">
            <Sparkles className="h-3.5 w-3.5" />
            一行快速粘贴识别
          </div>
          <div className="flex gap-2">
            <input
              value={quickInput}
              onChange={(e) => {
                setQuickInput(e.target.value);
                setParseFeedback(null);
              }}
              placeholder="请粘贴ISP的IP地址:端口:用户名:密码"
              className="flex-1 rounded-[10px] border border-black/[0.08] bg-white px-3 py-2 font-mono text-[12px] text-[#1D1D1F] outline-none transition focus:border-[#007AFF] focus:ring-2 focus:ring-[#007AFF]/15"
            />
            <button
              type="button"
              onClick={handleParse}
              className="inline-flex items-center gap-1 rounded-[10px] bg-[#007AFF]/10 px-3 py-2 text-[12px] font-medium text-[#007AFF] transition hover:bg-[#007AFF]/15"
            >
              <ClipboardPaste className="h-3.5 w-3.5" />
              识别
            </button>
          </div>
          {parseFeedback && (
            <p className="mt-1.5 text-[11.5px] text-[#248A3D]">
              {parseFeedback}
            </p>
          )}
        </div>

        {/* Structured inputs (protocol auto-detected on save) */}
        <div className="grid gap-2.5 sm:grid-cols-3">
          <div className="sm:col-span-2">
            <label className="mb-1 block text-[11px] text-[#6E6E73]">
              静态 ISP 地址 / 主机
            </label>
            <input
              value={value.server}
              onChange={(e) =>
                onChange({
                  ...value,
                  enabled: true,
                  explicit_protocol: false,
                  server: e.target.value,
                })
              }
              placeholder="IP 地址或主机名"
              className="w-full rounded-[10px] border border-black/[0.08] bg-white px-2.5 py-1.5 font-mono text-[12.5px] text-[#1D1D1F] outline-none focus:border-[#007AFF]"
            />
          </div>
          <div>
            <label className="mb-1 block text-[11px] text-[#6E6E73]">
              端口
            </label>
            <input
              type="number"
              value={value.port}
              onChange={(e) =>
                onChange({
                  ...value,
                  enabled: true,
                  explicit_protocol: false,
                  port: Number(e.target.value) || 0,
                })
              }
              placeholder="端口号"
              className="w-full rounded-[10px] border border-black/[0.08] bg-white px-2.5 py-1.5 font-mono text-[12.5px] text-[#1D1D1F] outline-none focus:border-[#007AFF]"
            />
          </div>
        </div>

        <div className="grid gap-2.5 sm:grid-cols-2">
          <div>
            <label className="mb-1 block text-[11px] text-[#6E6E73]">
              用户名（免密可留空）
            </label>
            <input
              value={value.username ?? ""}
              onChange={(e) =>
                onChange({
                  ...value,
                  enabled: true,
                  username: e.target.value.trim() || null,
                })
              }
              className="w-full rounded-[10px] border border-black/[0.08] bg-white px-2.5 py-1.5 font-mono text-[12.5px] text-[#1D1D1F] outline-none focus:border-[#007AFF]"
            />
          </div>
          <div>
            <label className="mb-1 block text-[11px] text-[#6E6E73]">
              密码
            </label>
            <input
              type="password"
              value={value.password ?? ""}
              onChange={(e) =>
                onChange({
                  ...value,
                  enabled: true,
                  password: e.target.value.trim() || null,
                })
              }
              className="w-full rounded-[10px] border border-black/[0.08] bg-white px-2.5 py-1.5 font-mono text-[12.5px] text-[#1D1D1F] outline-none focus:border-[#007AFF]"
            />
          </div>
        </div>

        {/* Apple Segmented Control for Scope */}
        <div className="flex items-center justify-between gap-2 pt-0.5">
          <span className="text-[11.5px] text-[#6E6E73]">分流范围</span>
          <div className="inline-flex rounded-[9px] bg-[#E5E5EA]/85 p-0.5 text-[11.5px]">
            {(
              [
                { id: "ai_only" as IspScope, label: "仅 Claude/AI（省流量）" },
                { id: "all_overseas" as IspScope, label: "全部海外" },
              ] as const
            ).map((opt) => (
              <button
                key={opt.id}
                type="button"
                onClick={() => onChange({ ...value, scope: opt.id })}
                className={`rounded-[7px] px-3 py-1 font-medium transition-all ${
                  value.scope === opt.id
                    ? "bg-white text-[#1D1D1F] shadow-[0_1px_2px_rgba(0,0,0,0.08)]"
                    : "text-[#6E6E73] hover:text-[#1D1D1F]"
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
