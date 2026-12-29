# Build MapLyric, run it in the background and start it at login
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
Stop-Process -Name maplyric -ErrorAction SilentlyContinue
if (Test-Path .\maplyric.exe) { $exe = ".\maplyric.exe" } else { cargo build --release; $exe = "target\release\maplyric.exe" }
if (-not (Test-Path $exe)) { throw "Build that bai" }
Start-Sleep -Seconds 1
$dir = "$env:APPDATA\MapLyric"
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $exe "$dir\maplyric.exe" -Force
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" MapLyric "`"$dir\maplyric.exe`" --background"
$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\MapLyric.lnk")
$link.TargetPath = "$dir\maplyric.exe"
$link.Save()
Start-Process "$dir\maplyric.exe"
Write-Host "Installed. MapLyric is running in the background."
