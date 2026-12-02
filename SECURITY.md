# Security & Privacy Policy

## Local-First & Zero Telemetry

- **100% local execution**: `claude-sk` runs entirely on your computer. It does not include analytics, telemetry, crash reporting, or remote control endpoints.
- **Credentials stay on disk locally**: Static residential ISP credentials are stored only in your OS user local app data directory (`profile.json`) and rendered into a local `mihomo` config file (`runtime/config.yaml`) bound strictly to `127.0.0.1`. They are never uploaded to any third-party service.
- **Transparent outbound requests**: The only external network requests initiated directly by `claude-sk` are:
  1. Optional live protocol detection (SOCKS5/HTTP handshake) to your configured ISP proxy when saving settings.
  2. Public GeoIP timezone lookup (`ipwho.is`, fallback `ip-api.com`) for your static ISP IP to align system timezone.
  3. User-triggered Health Check probes (`api.ipify.org`, `api6.ipify.org`, `claude.ai/cdn-cgi/trace`, and optional WebView inspection at `ip.net.coffee/claude/`).

## System Changes & Atomic Rollback

To prevent accidental leaks, `claude-sk` modifies three reversible local settings (all backed up before modification):

1. **OS System Proxy**: Points HTTP/HTTPS/SOCKS proxy to `127.0.0.1:17890` only while the shield is active (`WinINet` registry on Windows; `networksetup` on macOS). Original proxy settings are backed up to `prev_sysproxy*.json` and restored automatically when stopping the shield or quitting.
2. **Browser WebRTC Policy**: Sets `WebRtcIPHandlingPolicy = disable_non_proxied_udp` for installed Chromium browsers (Chrome, Edge, Brave; plus Arc on macOS) with previous values saved in `prev_env_guard.json`.
3. **OS Timezone**: Aligns system timezone to the static ISP's GeoIP timezone (saving original timezone in `prev_env_guard.json`). On macOS this requires explicit administrator confirmation via the standard system prompt.

All three can be reverted at any time via **Emergency Restore** inside the app or by running `scripts/restore-network.sh` (macOS) / `scripts/restore-network.bat` (Windows).

## Read-Only Safe Mode

- Set `CLAUDE_SK_SAFE_MODE=1` before launching `claude-sk` to run in read-only mode (rule inspection and diagnostics only; zero system proxy, timezone, WebRTC, or sidecar mutations).
- On macOS, if an existing third-party `*.egress` PF anchor is detected under `/etc/pf.anchors/`, `claude-sk` automatically locks into read-only Safe Mode so it never interferes with host-level egress firewalls.

## Reporting a Vulnerability

If you discover a security issue (e.g., proxy leak, credential exposure, command injection, or privilege boundary issue), please open a private security advisory via GitHub Security Advisories rather than posting exploit details in a public issue.
