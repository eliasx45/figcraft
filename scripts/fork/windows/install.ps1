# One-time setup of Elias's FigCraft fork on a Windows PC. Run in PowerShell (no admin needed):
#   irm https://raw.githubusercontent.com/eliasx45/figcraft/main/scripts/fork/windows/install.ps1 | iex
# It puts the launcher in %LOCALAPPDATA%\FigCraftFork, downloads the newest build of the fork's main,
# makes "FigCraft" shortcuts (Start menu, desktop) and opens FigCraft. Then: right-click the Start
# menu entry > Pin to taskbar. Every click on it updates from the fork's main first.
# Run over SSH it installs without opening anything (there is no desktop to open it on).
$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$root = Join-Path $env:LOCALAPPDATA "FigCraftFork"
New-Item -ItemType Directory -Force -Path $root | Out-Null
$launcher = Join-Path $root "launcher.ps1"
Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/eliasx45/figcraft/releases/download/fork-windows/launcher.ps1" -OutFile $launcher
$more = @()
if ($env:SSH_CONNECTION) {
    $more = @("-NoLaunch", "-Quiet")
    Write-Host "Downloading FigCraft (Elias's fork) over SSH: installs only, nothing opens..."
} else {
    Write-Host "Downloading FigCraft (Elias's fork). A progress window opens..."
}
& (Join-Path $PSHOME "powershell.exe") -NoProfile -ExecutionPolicy Bypass -File $launcher -Install @more
if ($LASTEXITCODE -eq 0) {
    Write-Host "Installed build: $((Get-Content -Raw -LiteralPath (Join-Path $root 'installed-commit')).Trim())"
    Write-Host "Done. Right-click 'FigCraft' in the Start menu > Pin to taskbar."
} else {
    Write-Host "Setup failed. Log: $(Join-Path $root 'launcher.log')"
}
