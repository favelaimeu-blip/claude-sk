@echo off
chcp 65001 >nul
echo ==================================================
echo   claude-sk Windows 紧急恢复（代理 / WebRTC / 时区）
echo ==================================================
echo.

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$key='HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings';" ^
  "$srv=(Get-ItemProperty -Path $key -Name ProxyServer -ErrorAction SilentlyContinue).ProxyServer;" ^
  "if ($srv -and $srv -like '*17890*') {" ^
  "  Set-ItemProperty -Path $key -Name ProxyEnable -Value 0;" ^
  "  Write-Host '[恢复代理] 已清理残留的 127.0.0.1:17890 系统代理';" ^
  "} else {" ^
  "  Write-Host '[恢复代理] 未检测到残留的 17890 系统代理';" ^
  "};" ^
  "Get-Process mihomo -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue;" ^
  "$envBackup = Join-Path $env:LOCALAPPDATA 'claude-sk\runtime\prev_env_guard.json';" ^
  "if (Test-Path $envBackup) {" ^
  "  Write-Host '[恢复环境] 正在还原浏览器 WebRTC 与系统时区...';" ^
  "  $data = Get-Content $envBackup -Raw | ConvertFrom-Json;" ^
  "  foreach ($e in $data.webrtc_entries) {" ^
  "    $p = 'HKCU:\' + $e.target;" ^
  "    if ($e.existed -and $e.previous_value) {" ^
  "      New-Item -Path $p -Force | Out-Null;" ^
  "      Set-ItemProperty -Path $p -Name WebRtcIPHandlingPolicy -Value $e.previous_value;" ^
  "    } elseif (Test-Path $p) {" ^
  "      Remove-ItemProperty -Path $p -Name WebRtcIPHandlingPolicy -ErrorAction SilentlyContinue;" ^
  "    }" ^
  "    Write-Host ('  - 已还原 ' + $e.browser + ' WebRTC 策略');" ^
  "  };" ^
  "  if ($data.original_timezone -and $data.original_timezone -ne 'Unknown') {" ^
  "    & tzutil /s $data.original_timezone;" ^
  "    Write-Host ('  - 已还原原系统时区: ' + $data.original_timezone);" ^
  "  };" ^
  "  Remove-Item $envBackup -Force -ErrorAction SilentlyContinue;" ^
  "}"

echo.
echo 恢复完成！按任意键关闭窗口...
pause >nul
