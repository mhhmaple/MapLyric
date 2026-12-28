# Build MapLyric, cho chay ngam va tu mo khi dang nhap
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
Stop-Process -Name maplyric -ErrorAction SilentlyContinue
if (Test-Path .\maplyric.exe) { $exe = ".\maplyric.exe" } else { cargo build --release; $exe = "target\release\maplyric.exe" }
if (-not (Test-Path $exe)) { throw "Build that bai" }
Start-Sleep -Seconds 1
$dir = "$env:APPDATA\MapLyric"
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $exe "$dir\maplyric.exe" -Force
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" MapLyric "`"$dir\maplyric.exe`""
Start-Process "$dir\maplyric.exe"
Write-Host "Da cai. MapLyric dang chay ngam."
