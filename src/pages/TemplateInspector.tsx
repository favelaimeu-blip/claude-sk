import { useState } from "react";
import { Check, Copy, FileCode2 } from "lucide-react";
import { useAppStore } from "../store/useAppStore";

export function TemplateInspector() {
  const { dryRunBundle, profile, setActiveTab } = useAppStore();
  const [copied, setCopied] = useState(false);

  if (!profile || !dryRunBundle) {
    return (
      <div className="mx-auto max-w-[540px] pt-14 text-center">
        <div className="apple-card rounded-[24px] p-10">
          <div className="mx-auto mb-4 flex h-14 w-14 items-center justify-center rounded-[18px] bg-[#F5F5F7] text-[#86868B]">
            <FileCode2 className="h-7 w-7" strokeWidth={1.7} />
          </div>
          <h2 className="text-[19px] font-semibold tracking-[-0.02em] text-[#1D1D1F]">
            暂无已生成的配置
          </h2>
          <p className="mt-1.5 text-[13px] text-[#6E6E73]">
            在「快速配置」保存静态 ISP 后，可在此透明审查每一行生成的代理与分流规则。
          </p>
          <button
            onClick={() => setActiveTab("connect")}
            className="mt-6 rounded-full bg-[#007AFF] px-6 py-2.5 text-[13.5px] font-medium text-white shadow-[0_2px_10px_rgba(0,122,255,0.28)] transition hover:bg-[#0066D6]"
          >
            前往配置
          </button>
        </div>
      </div>
    );
  }

  const content = dryRunBundle.mihomo_config;

  const handleCopy = async () => {
    await navigator.clipboard.writeText(content);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-[24px] font-semibold tracking-[-0.028em] text-[#1D1D1F]">
            规则审查
          </h1>
          <p className="text-[12.5px] text-[#6E6E73]">
            隔离端口 17890 / 19090 · Claude 全域严格锁死静态 ISP · 普通外网走本机 VPN 省流量
          </p>
        </div>

        <button
          onClick={() => void handleCopy()}
          className="inline-flex items-center gap-1.5 rounded-full border border-black/[0.08] bg-white px-3.5 py-1.5 text-[12px] font-medium text-[#1D1D1F] shadow-2xs transition hover:bg-[#F9F9FB]"
        >
          {copied ? (
            <>
              <Check className="h-3.5 w-3.5 text-[#34C759]" />
              已复制
            </>
          ) : (
            <>
              <Copy className="h-3.5 w-3.5 text-[#6E6E73]" />
              复制配置
            </>
          )}
        </button>
      </div>

      <pre className="apple-card max-h-[560px] overflow-auto rounded-[18px] p-5 font-mono text-[12px] leading-relaxed text-[#1D1D1F]">
        {content}
      </pre>
    </div>
  );
}
