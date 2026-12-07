# FigCraft fork launcher for Windows (the Windows twin of scripts/fork/app.sh; modelled on the
# OpenBot fork's scripts/fork/windows/launcher.ps1).
#
# Every click: when the fork's main has a newer Windows build than the one installed, download it
# (GitHub builds it on each push: .github/workflows/fork-windows.yml), swap it in, then open
# FigCraft with its remote control on (FIGCRAFT_CONTROL_PORT, 7979 unless set, as app.sh does).
# A running FigCraft is never replaced: the click just brings it forward. No network or a failed
# download opens the installed copy.
#
# Install: irm https://raw.githubusercontent.com/eliasx45/figcraft/main/scripts/fork/windows/install.ps1 | iex
#   -Install     first run: also makes the Start menu and desktop shortcuts (taskbar-pinnable)
#   -NoLaunch    update only, do not open FigCraft (CI, an install over SSH)
#   -Quiet       no window (CI, SSH)
#   -Source <p>  a folder or URL holding commit.txt, FigCraft-fork-win-x64.zip and launcher.ps1
#   -DryRun      print installed / release commit and whether it would update; change nothing
#   -Api <url>   the GitHub repo API that orders commits (tests point it elsewhere)
#
# Never older: a build is installed only when its commit is a descendant of the installed one
# (GitHub compare API), and the zip must carry that same commit (fork-commit.txt). Anything else
# (older, diverged, unknown, no answer) keeps the installed copy.
#
# Windows PowerShell 5.1 compatible (no ?:, no ??): it is what every Windows 10/11 has.
param(
    [switch]$Install,
    [switch]$NoLaunch,
    [switch]$Quiet,
    [switch]$DryRun,
    [string]$Source = "https://github.com/eliasx45/figcraft/releases/download/fork-windows",
    [string]$Api = "https://api.github.com/repos/eliasx45/figcraft"
)
$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Root = Join-Path $env:LOCALAPPDATA "FigCraftFork"
$App = Join-Path $Root "app"
$Exe = Join-Path $App "figcraft.exe"
$Stamp = Join-Path $Root "installed-commit"
$Log = Join-Path $Root "launcher.log"
$ZipName = "FigCraft-fork-win-x64.zip"
# Remote control always on, as on Elias's Mac (scripts/fork/app.sh; docs/control-protocol.md:
# 127.0.0.1 only). 9877 is EffectCraft's.
$ControlPort = "7979"
New-Item -ItemType Directory -Force -Path $Root | Out-Null

function Write-Log([string]$Text) {
    if ($DryRun) { Write-Host $Text; return }
    Add-Content -LiteralPath $Log -Value ("{0:yyyy-MM-dd HH:mm:ss} {1}" -f (Get-Date), $Text)
}

$IsLocalSource = -not ($Source -match '^https?://')
Add-Type -AssemblyName System.Net.Http
$Http = New-Object System.Net.Http.HttpClient
$Http.Timeout = [TimeSpan]::FromMinutes(60)

function Get-SourceText([string]$Name) {
    if ($IsLocalSource) { return (Get-Content -Raw -LiteralPath (Join-Path $Source $Name)) }
    $short = New-Object System.Net.Http.HttpClient
    $short.Timeout = [TimeSpan]::FromSeconds(15)
    try { return $short.GetStringAsync("$Source/$Name").GetAwaiter().GetResult() } finally { $short.Dispose() }
}

# --- never older -----------------------------------------------------------------------------
# GitHub's answer to "where is $To from $From": ahead (descendant), identical, behind, diverged.
function Get-CommitOrder([string]$From, [string]$To) {
    $client = New-Object System.Net.Http.HttpClient
    $client.Timeout = [TimeSpan]::FromSeconds(15)
    $client.DefaultRequestHeaders.UserAgent.ParseAdd("figcraft-fork-launcher")
    $client.DefaultRequestHeaders.Accept.ParseAdd("application/vnd.github+json")
    try {
        # Page 2 of 1 commit: the answer without the file list (megabytes for a large diff).
        $json = $client.GetStringAsync("${Api}/compare/${From}...${To}?per_page=1&page=2").GetAwaiter().GetResult()
        return [string](ConvertFrom-Json $json).status
    } catch {
        return "no answer ($($_.Exception.Message))"
    } finally { $client.Dispose() }
}

# Ok only for a release commit that descends from the installed one (or nothing installed), so a
# stale asset, an out-of-order or re-run build or a manual run of an old commit never goes back.
function Test-UpdateAllowed([string]$Installed, [string]$Latest) {
    if ($Latest -notmatch '^[0-9a-f]{40}$') { return @{ Ok = $false; Why = "the release names no commit" } }
    if (-not $Installed) { return @{ Ok = $true; Why = "nothing installed" } }
    if ($Latest -eq $Installed) { return @{ Ok = $false; Why = "already installed" } }
    $order = Get-CommitOrder $Installed $Latest
    if ($order -eq "ahead") { return @{ Ok = $true; Why = "newer than the installed build" } }
    return @{ Ok = $false; Why = "$Latest is not newer than the installed $Installed (GitHub: $order)" }
}

# The commit the build in $Folder was made from (the workflow writes fork-commit.txt into the zip).
function Get-BuildCommit([string]$Folder) {
    $file = Join-Path $Folder "fork-commit.txt"
    if (-not (Test-Path -LiteralPath $file)) { return "" }
    return (Get-Content -Raw -LiteralPath $file).Trim()
}

function Get-Running {
    return @(Get-Process -Name figcraft -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -and $_.Path.StartsWith($App, [StringComparison]::OrdinalIgnoreCase) } catch { $false }
    })
}
function Test-Running { return [bool](Get-Running) }

function Open-FigCraft {
    if ($NoLaunch) { return }
    if (-not (Test-Path -LiteralPath $Exe)) { throw "FigCraft is not installed yet ($Exe)." }
    if (-not $env:FIGCRAFT_CONTROL_PORT) { $env:FIGCRAFT_CONTROL_PORT = $ControlPort }
    Start-Process -FilePath $Exe -WorkingDirectory $App
    Write-Log "opened FigCraft (control port $env:FIGCRAFT_CONTROL_PORT)"
}

# A second figcraft.exe would open a second window: bring the running one forward instead.
function Show-Running {
    if ($NoLaunch) { return }
    foreach ($p in (Get-Running)) {
        if ($p.MainWindowHandle -ne [IntPtr]::Zero) {
            try { (New-Object -ComObject WScript.Shell).AppActivate($p.Id) | Out-Null } catch {}
            return
        }
    }
}

# --- progress window -------------------------------------------------------------------------
$script:Form = $null
$script:Skip = $false
function Show-Progress([string]$Text) {
    if ($Quiet) { return }
    if (-not $script:Form) {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        [System.Windows.Forms.Application]::EnableVisualStyles()
        $f = New-Object System.Windows.Forms.Form
        $f.Text = "FigCraft"
        $f.ClientSize = New-Object System.Drawing.Size(440, 120)
        $f.StartPosition = "CenterScreen"
        $f.FormBorderStyle = "FixedDialog"
        $f.MaximizeBox = $false
        $f.MinimizeBox = $false
        $f.TopMost = $true
        if (Test-Path -LiteralPath $Exe) {
            try { $f.Icon = [System.Drawing.Icon]::ExtractAssociatedIcon($Exe) } catch {}
        }
        $l = New-Object System.Windows.Forms.Label
        $l.Name = "status"
        $l.SetBounds(16, 14, 408, 22)
        $l.Font = New-Object System.Drawing.Font("Segoe UI", 10)
        $b = New-Object System.Windows.Forms.ProgressBar
        $b.Name = "bar"
        $b.SetBounds(16, 44, 408, 18)
        $s = New-Object System.Windows.Forms.Button
        $s.Text = "Open without updating"
        $s.SetBounds(264, 78, 160, 28)
        $s.add_Click({ $script:Skip = $true })
        $f.Controls.AddRange(@($l, $b, $s))
        $f.add_FormClosing({ $script:Skip = $true })
        $f.Show()
        $script:Form = $f
    }
    $script:Form.Controls["status"].Text = $Text
    [System.Windows.Forms.Application]::DoEvents()
}
function Set-Progress([int]$Percent) {
    if (-not $script:Form) { return }
    $script:Form.Controls["bar"].Value = [Math]::Max(0, [Math]::Min(100, $Percent))
    [System.Windows.Forms.Application]::DoEvents()
}
function Close-Progress {
    if ($script:Form) { $script:Form.Hide(); $script:Form.Dispose(); $script:Form = $null }
}

# --- download --------------------------------------------------------------------------------
# Returns $false when the user chose "Open without updating".
function Get-SourceFile([string]$Name, [string]$Target) {
    if ($IsLocalSource) { Copy-Item -LiteralPath (Join-Path $Source $Name) -Destination $Target -Force; return $true }
    $response = $Http.GetAsync("$Source/$Name", [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
    if (-not $response.IsSuccessStatusCode) { throw "Download of $Name failed: HTTP $([int]$response.StatusCode)" }
    $total = $response.Content.Headers.ContentLength
    $in = $response.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
    $out = [System.IO.File]::Create($Target)
    try {
        $buffer = New-Object byte[] (1024 * 1024)
        $done = 0L
        while (($n = $in.Read($buffer, 0, $buffer.Length)) -gt 0) {
            $out.Write($buffer, 0, $n)
            $done += $n
            if ($total) {
                Set-Progress ([int](100 * $done / $total))
                if ($script:Form) {
                    $script:Form.Controls["status"].Text = ("Updating FigCraft from Elias's main: {0:N0} of {1:N0} MB" -f ($done / 1MB), ($total / 1MB))
                }
            }
            if ($script:Skip) { return $false }
        }
    } finally { $out.Dispose(); $in.Dispose(); $response.Dispose() }
    return $true
}

# --- shortcuts -------------------------------------------------------------------------------
# A hidden PowerShell runs this launcher; the icon is FigCraft's.
function New-LauncherShortcut([string]$Path) {
    $shell = New-Object -ComObject WScript.Shell
    $lnk = $shell.CreateShortcut($Path)
    $lnk.TargetPath = Join-Path $PSHOME "powershell.exe"
    $lnk.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$(Join-Path $Root 'launcher.ps1')`""
    $lnk.WorkingDirectory = $Root
    $lnk.IconLocation = "$Exe,0"
    $lnk.Description = "FigCraft (Elias's fork): updates from his main, then opens"
    $lnk.WindowStyle = 7
    $lnk.Save()
    Write-Log "shortcut $Path"
}

function Install-Shortcuts {
    New-LauncherShortcut (Join-Path ([Environment]::GetFolderPath("Programs")) "FigCraft.lnk")
    New-LauncherShortcut (Join-Path ([Environment]::GetFolderPath("Desktop")) "FigCraft.lnk")
}

# --- main ------------------------------------------------------------------------------------
# Dot-sourced (scripts/fork/windows/launcher.test.ps1): the functions only.
if ($MyInvocation.InvocationName -eq '.') { return }
try {
    $running = Test-Running
    if ($running -and -not $DryRun) {
        Write-Log "FigCraft is already running: bring it forward"
        Show-Running
        exit 0
    }
    $installed = ""
    if ((Test-Path -LiteralPath $Stamp) -and (Test-Path -LiteralPath $Exe)) { $installed = (Get-Content -Raw -LiteralPath $Stamp).Trim() }
    $latest = ""
    try { $latest = (Get-SourceText "commit.txt").Trim() } catch { Write-Log "no update check: $($_.Exception.Message)" }
    $update = $false
    if ($latest -and $latest -ne $installed) {
        $decision = Test-UpdateAllowed $installed $latest
        $update = $decision.Ok
        if (-not $update) { Write-Log "no update: $($decision.Why)" }
    }
    if ($DryRun) {
        Write-Host ("installed {0}; release {1}; running {2}; would update: {3}" -f $installed, $latest, $running, $update)
        exit 0
    }

    if ($update) {
        Write-Log "updating $installed -> $latest"
        Show-Progress "Updating FigCraft from Elias's main..."
        $zip = Join-Path $Root "download.zip"
        $finished = Get-SourceFile $ZipName $zip
        if ($finished) {
            Show-Progress "Installing..."
            $new = Join-Path $Root "app-new"
            $old = Join-Path $Root "app-old"
            foreach ($dir in @($new, $old)) { if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force } }
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            [System.IO.Compression.ZipFile]::ExtractToDirectory($zip, $new)
            if (-not (Test-Path -LiteralPath (Join-Path $new "figcraft.exe"))) { throw "The download has no figcraft.exe." }
            $built = Get-BuildCommit $new
            if ($built -ne $latest) { throw "The download is build '$built', not $latest (the release changed meanwhile): click again." }
            if (Test-Running) { throw "FigCraft was opened during the update: quit it and click again." }
            if (Test-Path -LiteralPath $App) { Rename-Item -LiteralPath $App -NewName "app-old" }
            Rename-Item -LiteralPath $new -NewName "app"
            Set-Content -LiteralPath $Stamp -Value $latest -NoNewline
            Remove-Item -LiteralPath $zip -Force
            if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue }
            # The launcher of the same build replaces this one for the next click.
            try { Get-SourceFile "launcher.ps1" (Join-Path $Root "launcher.ps1.new") | Out-Null; Move-Item -Force (Join-Path $Root "launcher.ps1.new") (Join-Path $Root "launcher.ps1") } catch { Write-Log "launcher not refreshed: $($_.Exception.Message)" }
            Write-Log "installed $latest"
        } else {
            Write-Log "update skipped by the user"
        }
        Close-Progress
    }
    if (-not (Test-Path -LiteralPath $Exe)) { throw "FigCraft could not be downloaded (see the log); nothing is installed yet." }
    if ($Install) { Install-Shortcuts }
    Open-FigCraft
    exit 0
} catch {
    Close-Progress
    Write-Log "failed: $($_.Exception.Message)"
    if (Test-Path -LiteralPath $Exe) {
        Open-FigCraft
        if ($Quiet) { exit 1 }
        exit 0
    }
    if (-not $Quiet) {
        Add-Type -AssemblyName System.Windows.Forms
        [System.Windows.Forms.MessageBox]::Show("FigCraft could not be installed: $($_.Exception.Message)`n`nLog: $Log", "FigCraft") | Out-Null
    } else {
        Write-Error $_.Exception.Message
    }
    exit 1
}
