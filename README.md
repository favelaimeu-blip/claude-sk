# claude-sk

[English](./README.md) | [简体中文](./README_CN.md)

**Claude keeps flagging your IP?** Lock Claude Web + Claude Code to one static residential IP, locally.

A lightweight, local-first desktop split-tunneling utility built with **Tauri v2 + Rust + React + `mihomo`** that locks **Claude Web** and **Claude Code CLI** onto a single dedicated static residential (ISP) IP—without routing the rest of your computer through the proxy or requiring a self-hosted VPS.

> **Disclaimer:** `claude-sk` is an independent, open-source local network routing utility. It does **not** operate, sell, or bundle any proxy or VPN service; you bring your own compliant HTTP/SOCKS5 static residential proxy. `Claude` and `Anthropic` are trademarks of Anthropic, PBC; this project is not affiliated with or endorsed by Anthropic.

---

## Why `claude-sk`?

Developers traveling, working from coworking spaces, using cloud workstations, or sitting behind shared corporate/datacenter gateways often run into false-positive risk flags, CAPTCHA loops, or IP consistency mismatches across browser and terminal sessions.

`claude-sk` solves this locally with zero servers to maintain:

- **Fail-Closed AI Isolation (`AI-SHIELD`)**: Claude, Anthropic, Auth0, Cloudflare, and diagnostic endpoints are strictly bound to your dedicated static residential proxy with **zero fallback**—if your static IP briefly blips, requests fail closed instead of silently leaking your underlying shared IP.
- **Smart Split-Tunneling (Zero Wasted ISP Quota)**: In default Rule Mode, general web traffic, GitHub/Docker/npm/PyPI downloads, LAN, and OS updates bypass your static residential IP completely.
- **Direct Mode or Auto Local-Proxy Chaining**: Works out of the box on a direct network (`Direct → Static ISP`), or automatically detects and chains through an existing local proxy/VPN (`Local Proxy / TUN → Static ISP`) on isolated ports (`17890` / `19090` / `15353`) without touching existing proxy configs.
- **One-Line Paste & Live Wire-Level Protocol Detection**: Paste `IP:PORT:USER:PASS`, `user:pass@ip:port`, or `http://` / `socks5://` URIs—`claude-sk` performs a live handshake probe to detect HTTP vs SOCKS5 automatically.
- **Automatic Environment Hardening (1-Click Reversible)**:
  - Blocks QUIC UDP/443 and dual-stack IPv6 leaks in the local routing engine.
  - Applies browser `WebRtcIPHandlingPolicy = disable_non_proxied_udp` (Chrome, Edge, Brave; plus Arc on macOS).
  - Syncs OS timezone to match your static ISP's GeoIP region (with full atomic backup & 1-click rollback).
- **Claude Code CLI Parity**: One-click copy of `HTTP_PROXY` / `HTTPS_PROXY=http://127.0.0.1:17890` so terminal requests exit through the exact same residential IP as your browser.
- **100% Local & Auditable**: Inspect the exact generated `mihomo` YAML rules inside the app (`Rule Audit`). No telemetry, no cloud sync.
- **Menu Bar / Tray Persistence + Safe Mode**: Closing the window keeps protection running quietly in the menu bar/tray; quitting atomically restores your prior system proxy.

---

## Traffic Architecture

```text
Browser / Claude Code CLI
          │
          ▼  (127.0.0.1:17890 · isolated local mihomo core)
   ┌──────┴──────────────────────────────────────────────┐
   │                    claude-sk Core                    │
   │  • IPv6 & QUIC UDP/443 on AI domains ──▶ REJECT      │
   │  • LAN / Local / Apple / CN direct   ──▶ DIRECT      │
   │  • General Web & Dev (Rule Mode)     ──▶ Direct /    │
   │                                          Local Proxy │
   │  • Claude / Anthropic / Auth0 / CF   ──▶ AI-SHIELD   │
   └─────────────────────────┬───────────────────────────┘
                             │  (strict fail-closed, zero fallback)
                             ▼
            [ Optional Local Proxy / Direct ]
                             │
                             ▼
              Your Dedicated Static ISP Proxy
                   (HTTP or SOCKS5)
                             │
                             ▼
              claude.ai / api.anthropic.com
```

---

## Compatible Static Residential ISP

`claude-sk` works with **any** standard HTTP or SOCKS5 dedicated static residential (ISP) proxy provider (`IP:PORT:USER:PASS`, `user:pass@ip:port`, or `http://` / `socks5://`).

- **Tested & Verified Compatible**: [**IPRoyal Static Residential Proxies**](https://iproyal.sjv.io/gRZAYX)
  - Supports single-IP monthly US static residential plans (HTTP & SOCKS5) with optional Zero Fraud Score (IPQS) filtering; pastes directly into `claude-sk` in one line.
  - Recommended setup: `Static Residential` → `United States` → `1 Proxy` → paste `IP:PORT:USER:PASS`.

> *Disclosure: The IPRoyal link above is a referral link. Using it does not add any extra cost to you and helps support ongoing maintenance of this free open-source project.*

---

## Quick Start

### Option 1: Download Pre-Built Releases

Download the latest release from [GitHub Releases](../../releases):

- **macOS Universal (`.dmg`)** — Apple Silicon (M1–M4) & Intel (macOS 12+)
  > Because community builds are ad-hoc signed and not Apple-notarized, run once after dragging `claude-sk.app` into `/Applications`:
  > ```bash
  > xattr -cr /Applications/claude-sk.app
  > ```
- **Windows x64 Portable (`.zip`)** — Windows 10 / 11 (64-bit)
  > Extract the full archive keeping `claude-sk.exe`, `binaries/`, and `runtime/` together, then run `claude-sk.exe`.

### Option 2: Build From Source

#### Prerequisites

- Node.js 20+ & npm
- Rust stable toolchain (`rustup`)
- Platform Tauri v2 build tools (Xcode CLT on macOS; MSVC Build Tools + WebView2 on Windows)

#### Steps

```bash
# 1. Install frontend dependencies
npm install

# 2. Fetch official MetaCubeX mihomo sidecar & offline Geo databases
#    macOS / Linux (add --universal on macOS for arm64 + x86_64):
./scripts/fetch-runtime.sh
#    Windows (PowerShell):
#    .\scripts\fetch-runtime.ps1

# 3. Development mode (use CLAUDE_SK_SAFE_MODE=1 to keep host network untouched)
CLAUDE_SK_SAFE_MODE=1 npm run tauri dev

# 4. Production build
npm run tauri build
```

---

## Claude Code CLI Usage

While the shield is active, point your terminal to `claude-sk`'s isolated local proxy:

- **macOS / Linux (`zsh` / `bash`)**:
  ```bash
  export HTTP_PROXY=http://127.0.0.1:17890 HTTPS_PROXY=http://127.0.0.1:17890
  ```
- **Windows (PowerShell)**:
  ```powershell
  $env:HTTP_PROXY='http://127.0.0.1:17890'; $env:HTTPS_PROXY='http://127.0.0.1:17890'
  ```

---

## Safe Mode & Emergency Restore

- **Read-Only Safe Mode**: Launch with `CLAUDE_SK_SAFE_MODE=1` to inspect rendered rules and run read-only checks without modifying OS proxy, WebRTC, or timezone. On macOS, `claude-sk` also automatically enters Safe Mode if a third-party `*.egress` PF anchor already exists under `/etc/pf.anchors/`.
- **Emergency Restore**:
  - In-app: Click **Emergency Restore** (`紧急恢复网络`) to stop the sidecar and restore your original proxy, WebRTC policy, and timezone.
  - Standalone scripts:
    - macOS: `./scripts/restore-network.sh` (or `packaging/macos/restore-network.command`)
    - Windows: `scripts\restore-network.bat` (or `packaging\windows\restore-network.bat`)

---

## Security & License

- See [SECURITY.md](./SECURITY.md) for privacy details, exact system modifications, and vulnerability reporting.
- See [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md) for upstream attributions (`mihomo`, Geo databases, Tauri, React).
- Licensed under the **GNU General Public License v3.0** — see [LICENSE](./LICENSE).
