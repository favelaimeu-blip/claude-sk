import type { ServerProfile } from "../types";

const PREFIX = "csk://v1/";

function toBase64Utf8(str: string): string {
  const bytes = new TextEncoder().encode(str);
  let binary = "";
  for (const b of bytes) {
    binary += String.fromCharCode(b);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Utf8(b64url: string): string {
  const padded = b64url
    .replace(/-/g, "+")
    .replace(/_/g, "/")
    .padEnd(Math.ceil(b64url.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = Uint8Array.from(binary, (ch) => ch.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export function encodeProfileToCskCode(profile: ServerProfile): string {
  const json = JSON.stringify(profile);
  return `${PREFIX}${toBase64Utf8(json)}`;
}

export function decodeProfileFromCskCode(code: string): ServerProfile | null {
  const trimmed = code.trim();
  if (!trimmed.startsWith(PREFIX)) return null;
  try {
    const raw = fromBase64Utf8(trimmed.slice(PREFIX.length));
    const parsed = JSON.parse(raw) as Partial<ServerProfile> & {
      provisioned_at?: string;
    };

    if (!parsed.isp_landing?.server || !parsed.isp_landing?.port) {
      return null;
    }

    const isDirect =
      parsed.relay_mode === "direct" || parsed.local_vpn?.kind === "direct";

    return {
      relay_mode: isDirect ? "direct" : "local_vpn",
      local_vpn: parsed.local_vpn ?? null,
      label:
        parsed.label ||
        `静态 ISP 护盾 (${parsed.isp_landing.server})`,
      server_ip:
        parsed.server_ip || (isDirect ? "direct-network" : "127.0.0.1:7890"),
      created_at:
        parsed.created_at ||
        parsed.provisioned_at ||
        new Date().toISOString(),
      isp_landing: parsed.isp_landing,
      routing_mode: parsed.routing_mode ?? "rule",
    };
  } catch {
    return null;
  }
}
