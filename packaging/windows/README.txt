claude-sk v0.3.1 — Windows x64 Portable Edition
=================================================================

[中文快速上手]

1. 解压运行
   将本压缩包完整解压到任意目录（保持 claude-sk.exe、binaries\ 和 runtime\
   在同一个文件夹下），直接双击 claude-sk.exe 即可运行。

2. 三步启用全链路防泄漏护盾
   - 支持直连网络，也支持自动借道你电脑上已开启的本地代理 / VPN；
   - 打开 claude-sk，粘贴一行独享静态住宅 ISP（格式：IP:端口:用户名:密码）：
     * 自动探测 HTTP / SOCKS5 协议；
     * 自动加固 Chrome / Edge / Brave 的 WebRTC 防泄漏策略（已开浏览器重启一次即生效）；
     * 自动识别静态 ISP 归属地并同步系统时区（兜底 Pacific Standard Time）。
   - 点击「开启防泄漏护盾」并运行「标准体检」确认出口一致。
   - 关闭主窗口后会自动缩进右下角系统托盘持续防护。

3. Claude Code 终端一键走独享静态 ISP（PowerShell）
   $env:HTTP_PROXY='http://127.0.0.1:17890'; $env:HTTPS_PROXY='http://127.0.0.1:17890'

4. 一键还原系统代理、WebRTC 与原时区
   可在客户端点击「还原原时区与 WebRTC」或「紧急恢复网络」无痕还原；
   也可直接双击同目录的 restore-network.bat 一键恢复。

-----------------------------------------------------------------

[English Quick Start]

1. Extract & Run
   Extract the entire archive keeping claude-sk.exe, binaries\, and runtime\
   together, then double-click claude-sk.exe.

2. 3-Step Setup (with Auto WebRTC & Geo Timezone Sync)
   - Works directly over your default network or chains automatically through an existing local proxy/VPN.
   - Launch claude-sk and paste your static residential ISP line (host:port:username:password).
     claude-sk automatically detects HTTP/SOCKS5, applies browser WebRTC leak protection
     (disable_non_proxied_udp), and syncs Windows timezone to match your ISP geolocation
     (fallback: Pacific Standard Time).
   - Enable the shield and run Health Check. Restart open browsers once for WebRTC policy.

3. Restore Anytime
   Use "Restore Timezone & WebRTC" or "Emergency Restore" inside the app, or
   double-click restore-network.bat.

Tested Static Residential ISP Reference (Referral Link):
   https://iproyal.cn/?r=1662697
