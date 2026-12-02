claude-sk v0.3.1 — macOS Universal (Apple Silicon M1–M4 & Intel)
=================================================================

[中文快速上手]

1. 安装应用
   将 claude-sk.app 拖入「应用程序 (Applications)」文件夹。

2. 首次打开说明（社区开源版未做 Apple 商业公证）
   因为本开源版本未购买 Apple Developer 商业公证，首次双击若提示
   「无法验证开发者」或「已损坏」，请任选以下方式之一放行：
   - 方式 A：在「终端」执行一行命令后双击打开：
     xattr -cr /Applications/claude-sk.app
   - 方式 B：打开「系统设置 → 隐私与安全性」，点击底部的「仍要打开」。

3. 三步启用全链路防泄漏护盾
   - 支持直连网络，也支持自动借道你电脑上已开启的本地代理 / VPN；
   - 打开 claude-sk，粘贴一行独享静态住宅 ISP（格式：IP:端口:用户名:密码）：
     * 自动探测 HTTP / SOCKS5 协议；
     * 自动加固 Chrome / Edge / Brave / Arc 的 WebRTC 防泄漏策略（已开浏览器重启一次即生效）；
     * 自动识别静态 ISP 归属地并同步系统时区（兜底 America/Los_Angeles，macOS 会请求一次系统授权）。
   - 点击「开启防泄漏护盾」并运行「标准体检」确认出口一致。

4. Claude Code 终端一键走独享静态 ISP
   export HTTP_PROXY=http://127.0.0.1:17890 HTTPS_PROXY=http://127.0.0.1:17890

5. 一键还原系统代理、WebRTC 与原时区
   可在客户端点击「还原原时区与 WebRTC」或「紧急恢复网络」无痕还原；
   也可双击同目录的 restore-network.command 一键恢复。

-----------------------------------------------------------------

[English Quick Start]

1. Install
   Drag claude-sk.app into your Applications folder.

2. First Launch (Unsigned Open-Source Build)
   This community open-source build is ad-hoc signed and not Apple-notarized. Run once in Terminal:
     xattr -cr /Applications/claude-sk.app
   Or go to System Settings -> Privacy & Security -> "Open Anyway".

3. 3-Step Setup (with Auto WebRTC & Geo Timezone Sync)
   - Works directly over your default network or chains automatically through an existing local proxy/VPN.
   - Launch claude-sk and paste your static residential ISP line (host:port:username:password).
     claude-sk automatically detects HTTP/SOCKS5, applies browser WebRTC leak protection
     (disable_non_proxied_udp), and syncs system timezone to match your ISP geolocation
     (fallback: America/Los_Angeles; macOS prompts once for timezone authorization).
   - Enable the shield and run Health Check. Restart open browsers once for WebRTC policy.

4. Restore Anytime
   Use "Restore Timezone & WebRTC" or "Emergency Restore" inside the app, or
   double-click restore-network.command.

Tested Static Residential ISP Reference (Referral Link):
   https://iproyal.cn/?r=1662697
