#!/bin/bash
# claude-sk v0.3.1 — macOS Emergency Network, WebRTC & Timezone Restore Script
# Safely clears leftover 127.0.0.1:17890 proxy and restores backed-up browser WebRTC & timezone.

set -euo pipefail

echo "=================================================="
echo "  claude-sk macOS 紧急恢复（代理 / WebRTC / 时区）"
echo "=================================================="
echo ""

CLEARED=0
while IFS= read -r svc; do
  [[ -z "$svc" || "$svc" == \** || "$svc" == An\ asterisk* ]] && continue

  for kind in "webproxy:setwebproxystate" "securewebproxy:setsecurewebproxystate" "socksfirewallproxy:setsocksfirewallproxystate"; do
    get_flag="-get${kind%%:*}"
    set_flag="-${kind##*:}"
    info=$(/usr/sbin/networksetup "$get_flag" "$svc" 2>/dev/null || true)
    if echo "$info" | grep -q "Enabled: Yes" && echo "$info" | grep -q "Port: 17890"; then
      echo "[恢复代理] 清理 $svc ($get_flag -> 17890)..."
      /usr/sbin/networksetup "$set_flag" "$svc" off
      CLEARED=$((CLEARED + 1))
    fi
  done
done < <(/usr/sbin/networksetup -listallnetworkservices)

pkill -f "claude-sk/runtime/config.yaml" 2>/dev/null || true

ENV_BACKUP="$HOME/Library/Application Support/claude-sk/runtime/prev_env_guard.json"
if [[ -f "$ENV_BACKUP" ]]; then
  echo "[恢复环境] 检测到环境加固备份，正在还原浏览器 WebRTC 与系统时区..."
  /usr/bin/python3 - "$ENV_BACKUP" <<'PY'
import json, os, subprocess, sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as f:
    data = json.load(f)

for entry in data.get("webrtc_entries", []):
    target = entry.get("target")
    if not target:
        continue
    if entry.get("existed") and entry.get("previous_value"):
        subprocess.run(["/usr/bin/defaults", "write", target, "WebRtcIPHandlingPolicy", "-string", entry["previous_value"]], check=False)
    else:
        subprocess.run(["/usr/bin/defaults", "delete", target, "WebRtcIPHandlingPolicy"], stderr=subprocess.DEVNULL, check=False)
    print(f"  - 已还原 {entry.get('browser', target)} WebRTC 策略")

orig_tz = (data.get("original_timezone") or "").strip()
if orig_tz and "/" in orig_tz and ".." not in orig_tz:
    print(f"  - 正在请求系统授权还原时区为: {orig_tz}")
    script = f'do shell script "/usr/sbin/systemsetup -settimezone \'{orig_tz}\'" with administrator privileges'
    subprocess.run(["/usr/bin/osascript", "-e", script], check=False)

try:
    os.remove(path)
except OSError:
    pass
PY
fi

if [[ "$CLEARED" -gt 0 ]]; then
  echo ""
  echo "已完成！已清理 $CLEARED 项残留代理设置。"
else
  echo "未检测到残留的 127.0.0.1:17890 系统代理。"
fi

echo ""
echo "按回车键关闭窗口..."
read -r
