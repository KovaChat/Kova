$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$setup = Join-Path ([System.IO.Path]::GetTempPath()) "KovaApp-win-Setup.exe"
Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/KovaChat/Kova/releases/latest/download/KovaApp-win-Setup.exe" -OutFile $setup
Start-Process -Wait -FilePath $setup
Remove-Item $setup
