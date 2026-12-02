import type { IspLandingConfig, IspProtocol } from "../types";

export interface ParsedIspResult {
  protocol: IspProtocol;
  explicitProtocol: boolean;
  server: string;
  port: number;
  username: string | null;
  password: string | null;
}

const LIKELY_HTTP_PORTS = new Set([12323, 51523, 8080, 3128, 8000, 8888, 9000]);

function guessProtocolByPort(port: number): IspProtocol {
  if (LIKELY_HTTP_PORTS.has(port)) return "http";
  return "socks5";
}

/**
 * Parses common static residential / ISP proxy strings:
 * - IP:PORT:USER:PASS
 * - socks5://USER:PASS@IP:PORT
 * - http://USER:PASS@IP:PORT
 * - USER:PASS@IP:PORT
 * - IP:PORT
 */
export function parseIspProxyString(raw: string): ParsedIspResult | null {
  const text = raw.trim();
  if (!text) return null;

  // 1. URI form: socks5://... or http://...
  const schemeMatch = text.match(/^(socks5h?|https?):\/\/(.+)$/i);
  if (schemeMatch) {
    const scheme = schemeMatch[1].toLowerCase();
    const protocol: IspProtocol = scheme.startsWith("http") ? "http" : "socks5";
    try {
      const normalized = `http://${schemeMatch[2]}`;
      const u = new URL(normalized);
      const port = Number(u.port);
      if (!u.hostname || !port || port < 1 || port > 65535) return null;
      return {
        protocol,
        explicitProtocol: true,
        server: u.hostname,
        port,
        username: u.username ? decodeURIComponent(u.username) : null,
        password: u.password ? decodeURIComponent(u.password) : null,
      };
    } catch {
      return null;
    }
  }

  // 2. user:pass@host:port
  if (text.includes("@")) {
    const atIdx = text.lastIndexOf("@");
    const authPart = text.slice(0, atIdx);
    const hostPart = text.slice(atIdx + 1);
    const colonHost = hostPart.lastIndexOf(":");
    if (colonHost <= 0) return null;
    const server = hostPart.slice(0, colonHost).trim();
    const port = Number(hostPart.slice(colonHost + 1).trim());
    if (!server || !port || port < 1 || port > 65535) return null;

    const colonAuth = authPart.indexOf(":");
    const username = colonAuth >= 0 ? authPart.slice(0, colonAuth) : authPart;
    const password = colonAuth >= 0 ? authPart.slice(colonAuth + 1) : null;
    return {
      protocol: guessProtocolByPort(port),
      explicitProtocol: false,
      server,
      port,
      username: username || null,
      password: password || null,
    };
  }

  // 3. host:port:user:pass OR host:port
  const parts = text.split(":");
  if (parts.length === 2 || parts.length >= 4) {
    const server = parts[0].trim();
    const port = Number(parts[1].trim());
    if (!server || !port || port < 1 || port > 65535) return null;
    if (parts.length === 2) {
      return {
        protocol: guessProtocolByPort(port),
        explicitProtocol: false,
        server,
        port,
        username: null,
        password: null,
      };
    }
    const username = parts[2].trim() || null;
    const password = parts.slice(3).join(":").trim() || null;
    return {
      protocol: guessProtocolByPort(port),
      explicitProtocol: false,
      server,
      port,
      username,
      password,
    };
  }

  return null;
}

export function createDefaultIspConfig(): IspLandingConfig {
  return {
    enabled: true,
    protocol: "socks5",
    explicit_protocol: false,
    server: "",
    port: 1080,
    username: null,
    password: null,
    scope: "ai_only",
  };
}
