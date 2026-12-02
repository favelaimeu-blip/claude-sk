@echo off
chcp 65001 >nul
title claude-sk Emergency Network Restore
echo [claude-sk] Stopping built-in mihomo and restoring Windows proxy, WebRTC, and timezone...
powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "Get-Process mihomo -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; " ^
  "$p = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings'; " ^
  "$b = Join-Path $env:LOCALAPPDATA 'claude-sk\runtime\prev_sysproxy.json'; " ^
  "if (Test-Path $b) { " ^
  "  $j = Get-Content $b -Raw | ConvertFrom-Json; " ^
  "  Set-ItemProperty -Path $p -Name ProxyEnable -Type DWord -Value ([int]$j.proxy_enable); " ^
  "  if ($j.proxy_server) { Set-ItemProperty -Path $p -Name ProxyServer -Type String -Value $j.proxy_server }; " ^
  "  Remove-Item $b -Force -ErrorAction SilentlyContinue; " ^
  "} else { " ^
  "  $cur = (Get-ItemProperty -Path $p -ErrorAction SilentlyContinue).ProxyServer; " ^
  "  if ($cur -like '*17890*') { Set-ItemProperty -Path $p -Name ProxyEnable -Type DWord -Value 0 }; " ^
  "}; " ^
  "$envBackup = Join-Path $env:LOCALAPPDATA 'claude-sk\runtime\prev_env_guard.json'; " ^
  "if (Test-Path $envBackup) { " ^
  "  $data = Get-Content $envBackup -Raw | ConvertFrom-Json; " ^
  "  foreach ($e in $data.webrtc_entries) { " ^
  "    $kp = 'HKCU:\' + $e.target; " ^
  "    if ($e.existed -and $e.previous_value) { " ^
  "      New-Item -Path $kp -Force | Out-Null; " ^
  "      Set-ItemProperty -Path $kp -Name WebRtcIPHandlingPolicy -Value $e.previous_value; " ^
  "    } elseif (Test-Path $kp) { " ^
  "      Remove-ItemProperty -Path $kp -Name WebRtcIPHandlingPolicy -ErrorAction SilentlyContinue; " ^
  "    } " ^
  "  }; " ^
  "  if ($data.original_timezone -and $data.original_timezone -ne 'Unknown') { " ^
  "    & tzutil /s $data.original_timezone; " ^
  "  }; " ^
  "  Remove-Item $envBackup -Force -ErrorAction SilentlyContinue; " ^
  "}; " ^
  "ipconfig /flushdns | Out-Null"
echo [claude-sk] Done! Network, WebRTC, and timezone restored cleanly.
pause
