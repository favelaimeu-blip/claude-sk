# claude-sk

[English](./README.md) | [简体中文](./README_CN.md)

**Claude 老是风控你的 IP？** 把 Claude Web + Claude Code 锁到同一个静态住宅 IP，纯本地运行。

基于 **Tauri v2 + Rust + React + `mihomo`** 构建的极简、纯本地桌面分流防泄漏客户端，帮助开发者将 **Claude Web** 与 **Claude Code CLI** 严格锁定到独享静态住宅（ISP）IP——无需自建 VPS，也不消耗静态 IP 流量去跑普通网页、GitHub 或视频。

> **免责声明：** `claude-sk` 是独立的开源本地网络分流工具，不运营、不销售也不内置任何代理或 VPN 服务，用户需自行准备合规的 HTTP / SOCKS5 静态住宅代理。`Claude` 与 `Anthropic` 为 Anthropic, PBC 的商标，本项目与 Anthropic 无任何关联。

---

## 核心特性

- **AI 流量严格锁定（零回落 Fail-Closed）**：`AI-SHIELD` 代理组仅包含你的独享静态住宅 ISP，绝不配置共享节点兜底；即便静态 IP 短暂波动，也会安全中断请求，杜绝静默降级暴露底层共享/机房 IP。
- **智能分流（0 浪费静态 ISP 流量）**：默认规则模式下，国内站点、Apple/iCloud、局域网直连，GitHub / npm / PyPI / 日常网页走原有网络，只有 Claude / Anthropic / Auth0 / Cloudflare 等关键域名走独享静态 ISP。
- **双模自适应（直连 / 自动串联本机代理）**：
  - 无前置代理环境（如海外宽带、办公网、云工作站）：自动以**直连模式**连接静态 ISP；
  - 已有本机代理 / VPN 环境：自动识别系统代理端口或全局 TUN 虚拟网卡并自动串联，使用独立隔离端口（`17890` / `19090` / `15353`），不改动现有软件配置。
- **一行粘贴 + 实时握手识别协议**：支持粘贴 `IP:端口:用户名:密码`、`user:pass@ip:port` 或 `http://` / `socks5://` URI，保存时自动执行真实网络握手探测 HTTP / SOCKS5 协议，无需手动猜测。
- **全链路防泄漏加固（支持一键无痕还原）**：
  - 本地核心阻断 IPv6 与 Claude/Anthropic 的 QUIC UDP/443 漏流；
  - 自动写入浏览器 `WebRtcIPHandlingPolicy = disable_non_proxied_udp`（Chrome / Edge / Brave，macOS 含 Arc）；
  - 自动查询静态 ISP 归属地并同步系统时区（所有修改均先本地备份，随时一键还原）。
- **Claude Code 终端出口一致**：一键复制 `HTTP_PROXY` / `HTTPS_PROXY=http://127.0.0.1:17890`，让终端与浏览器共用同一个静态住宅 IP。
- **100% 本地透明可审计**：零遥测、零云端上传，所有生成的 `mihomo` 分流规则可在「规则审查」页逐行审阅。
- **托盘 / 菜单栏常驻与安全退出**：关闭主窗口自动转入后台持续防护，退出程序自动还原原有系统代理。

---

## 流量拓扑

```text
浏览器 / Claude Code 终端
          │
          ▼  (127.0.0.1:17890 · 隔离 mihomo 内核)
   ┌──────┴──────────────────────────────────────────────┐
   │                    claude-sk Core                    │
   │  • IPv6 与 AI 域名 QUIC UDP/443      ──▶ REJECT      │
   │  • 局域网 / 国内常用站点 / Apple     ──▶ DIRECT      │
   │  • 日常海外开发与网页（规则模式）    ──▶ 直连 / 本机代理│
   │  • Claude / Anthropic / Auth0 / CF   ──▶ AI-SHIELD   │
   └─────────────────────────┬───────────────────────────┘
                             │  （严格单出口，零回落）
                             ▼
                [ 可选本机前置代理 / 直连网络 ]
                             │
                             ▼
                  你的独享静态住宅 ISP 代理
                      (HTTP 或 SOCKS5)
                             │
                             ▼
               claude.ai / api.anthropic.com
```

---

## 静态住宅 ISP 选购参考

`claude-sk` 兼容**任意**标准 HTTP / SOCKS5 独享静态住宅（ISP）代理（支持直接粘贴 `IP:端口:用户名:密码`、`user:pass@ip:port` 或 `http://` / `socks5://`）。

- **实测兼容推荐**：[**IPRoyal 静态住宅代理（Static Residential）**](https://iproyal.sjv.io/gRZAYX)
  - 支持按月单买 1 个美国独享静态住宅 IP（支持 HTTP / SOCKS5 与 IPQS 零欺诈分筛选），复制连接串可直接粘贴进 `claude-sk` 一键识别。
  - 推荐配置：`Static Residential` → `美国 (United States)` → `1 个代理` → 复制 `IP:PORT:USER:PASS` 粘贴即可。

> *说明：以上 IPRoyal 链接为邀请链接，不会增加你的额外费用，同时可以支持本开源项目的持续维护。*

---

## 快速开始

### 方式一：下载预编译版本

前往 [GitHub Releases](../../releases) 下载对应平台安装包：

- **macOS Universal (`.dmg`)** — 支持 Apple Silicon（M1–M4）与 Intel（macOS 12+）
  > 社区开源版未做 Apple 商业公证，拖入「应用程序」后首次打开请执行一次：
  > ```bash
  > xattr -cr /Applications/claude-sk.app
  > ```
- **Windows x64 便携版 (`.zip`)** — Windows 10 / 11（64 位）
  > 完整解压后保持 `claude-sk.exe`、`binaries\` 和 `runtime\` 在同一目录，直接双击运行。

### 方式二：从源码构建

#### 环境依赖

- Node.js 20+ 与 npm
- Rust 稳定版工具链（`rustup`）
- Tauri v2 系统编译依赖（macOS 需 Xcode Command Line Tools；Windows 需 MSVC Build Tools 与 WebView2）

#### 构建步骤

```bash
# 1. 安装前端依赖
npm install

# 2. 拉取官方 MetaCubeX mihomo 内核与离线 Geo 数据库
#    macOS / Linux（macOS 打包通用版可加 --universal）：
./scripts/fetch-runtime.sh
#    Windows (PowerShell)：
#    .\scripts\fetch-runtime.ps1

# 3. 安全开发预览（推荐加 CLAUDE_SK_SAFE_MODE=1，确保绝不改动开发机网络）
CLAUDE_SK_SAFE_MODE=1 npm run tauri dev

# 4. 打包发布版本
npm run tauri build
```

---

## Claude Code 终端代理配置

开启护盾后，在终端执行以下命令即可让 Claude Code 共用同一静态住宅 IP：

- **macOS / Linux（`zsh` / `bash`）**：
  ```bash
  export HTTP_PROXY=http://127.0.0.1:17890 HTTPS_PROXY=http://127.0.0.1:17890
  ```
- **Windows（PowerShell）**：
  ```powershell
  $env:HTTP_PROXY='http://127.0.0.1:17890'; $env:HTTPS_PROXY='http://127.0.0.1:17890'
  ```

---

## Safe Mode 与紧急恢复

- **只读安全模式（Safe Mode）**：启动前设置 `CLAUDE_SK_SAFE_MODE=1` 可强制只读运行；此外在 macOS 上若检测到 `/etc/pf.anchors/` 已存在第三方 `*.egress` 出口防火墙锚点，客户端会自动锁定只读 Safe Mode，避免与宿主机已有防泄漏规则冲突。
- **紧急恢复网络**：
  - 应用内：点击「紧急恢复网络」按钮，立即停止内核并无痕还原原有系统代理、WebRTC 与时区。
  - 独立恢复脚本：
    - macOS：执行 `./scripts/restore-network.sh`（或双击 `packaging/macos/restore-network.command`）
    - Windows：双击 `scripts\restore-network.bat`（或 `packaging\windows\restore-network.bat`）

---

## 安全与开源协议

- 隐私与系统变更说明详见 [SECURITY.md](./SECURITY.md)
- 第三方组件与许可证声明详见 [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md)
- 本项目采用 **GNU General Public License v3.0 (GPL-3.0)** 开源，详见 [LICENSE](./LICENSE)
