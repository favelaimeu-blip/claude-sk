#!/usr/bin/env bash
# claude-sk — macOS Emergency Restore (System Proxy / WebRTC / Timezone)
# Only clears leftover 127.0.0.1:17890 proxy entries and restores backed-up WebRTC & timezone.
# Never modifies host PF anchors or unrelated network settings.
set -euo pipefail

echo "[claude-sk] Stopping claude-sk mihomo sidecar (if running)..."
pkill -f "claude-sk/runtime/config.yaml" 2>/dev/null || true

CLEARED=0
while IFS= read -r svc; do
  [[ -z "$svc" || "$svc" == \** || "$svc" == An\ asterisk* ]] && continue

  for kind in "webproxy:setwebproxystate" "securewebproxy:setsecurewebproxystate" "socksfirewallproxy:setsocksfirewallproxystate"; do
    get_flag="-get${kind%%:*}"
    set_flag="-${kind##*:}"
    info=$(/usr/sbin/networksetup "$get_flag" "$svc" 2>/dev/null || true)
    if echo "$info" | grep -q "Enabled: Yes" && echo "$info" | grep -q "Port: 17890"; then
      echo "[claude-sk] Clearing leftover proxy on $svc ($get_flag -> 17890)..."
      /usr/sbin/networksetup "$set_flag" "$svc" off
      CLEARED=$((CLEARED + 1))
    fi
  done
done < <(/usr/sbin/networksetup -listallnetworkservices)

ENV_BACKUP="$HOME/Library/Application Support/claude-sk/runtime/prev_env_guard.json"
if [[ -f "$ENV_BACKUP" ]]; then
  echo "[claude-sk] Restoring backed-up browser WebRTC policies and timezone..."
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
        subprocess.run(
            ["/usr/bin/defaults", "write", target, "WebRtcIPHandlingPolicy", "-string", entry["previous_value"]],
            check=False,
        )
    else:
        subprocess.run(
            ["/usr/bin/defaults", "delete", target, "WebRtcIPHandlingPolicy"],
            stderr=subprocess.DEVNULL,
            check=False,
        )
    print(f"  - Restored {entry.get('browser', target)} WebRTC policy")

orig_tz = (data.get("original_timezone") or "").strip()
if orig_tz and "/" in orig_tz and ".." not in orig_tz:
    print(f"  - Requesting admin authorization to restore timezone: {orig_tz}")
    script = f'do shell script "/usr/sbin/systemsetup -settimezone \'{orig_tz}\'" with administrator privileges'
    subprocess.run(["/usr/bin/osascript", "-e", script], check=False)

try:
    os.remove(path)
except OSError:
    pass
PY
fi

if [[ "$CLEARED" -gt 0 ]]; then
  echo "[claude-sk] Done! Cleared ${CLEARED} leftover 127.0.0.1:17890 proxy entry(s)."
else
  echo "[claude-sk] Done! No leftover 127.0.0.1:17890 system proxy found."
fi
