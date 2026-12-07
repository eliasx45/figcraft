# Tests the launcher's never-older rule. No network: GitHub's answer is faked, and the end-to-end
# runs point -Api at a closed port or at a stand-in GitHub on 127.0.0.1. Windows PowerShell 5.1:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/fork/windows/launcher.test.ps1
#   ... -Live   also asks the real GitHub API about two known commits of the fork's main
param([switch]$Live)
$ErrorActionPreference = "Stop"
$launcher = Join-Path $PSScriptRoot "launcher.ps1"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("figcraft-fork-test-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$realLocalAppData = $env:LOCALAPPDATA
$script:Failures = 0
$script:Server = $null
function Check([string]$Name, [bool]$Ok) {
    if ($Ok) { Write-Host "ok   $Name" } else { Write-Host "FAIL $Name"; $script:Failures++ }
}

$A = "1111111111111111111111111111111111111111"
$B = "2222222222222222222222222222222222222222"
$C = "3333333333333333333333333333333333333333"
try {
    # Everything the launcher touches (its folder) stays in $tmp.
    $env:LOCALAPPDATA = $tmp
    . $launcher -NoLaunch -Quiet -Source $tmp

    Check "remote control on port 7979, as on the Mac (app.sh)" ($ControlPort -eq "7979")
    Check "install folder is FigCraftFork" ($Root -eq (Join-Path $tmp "FigCraftFork"))

    # --- the decision, with GitHub's answer faked ---
    $script:Answer = ""
    $script:Asked = 0
    function Get-CommitOrder([string]$From, [string]$To) { $script:Asked++; return $script:Answer }
    $script:Answer = "ahead"
    Check "nothing installed: install" (Test-UpdateAllowed "" $A).Ok
    Check "descendant: update" (Test-UpdateAllowed $A $B).Ok
    foreach ($answer in @("behind", "diverged", "identical", "no answer (timeout)", "")) {
        $script:Answer = $answer
        Check "GitHub says '$answer': keep the installed build" (-not (Test-UpdateAllowed $A $B).Ok)
    }
    $script:Answer = "ahead"
    $script:Asked = 0
    Check "same commit: no update" (-not (Test-UpdateAllowed $A $A).Ok)
    Check "release without a commit: no update" (-not (Test-UpdateAllowed $A "").Ok)
    Check "release with a garbled commit: no update" (-not (Test-UpdateAllowed $A "<html>Not Found</html>").Ok)
    Check "no GitHub call for those" ($script:Asked -eq 0)

    # --- the real launcher, end to end ---
    $releaseDir = Join-Path $tmp "source"
    $forkDir = Join-Path $tmp "FigCraftFork"
    function New-Release([string]$Commit, [string]$ZipCommit) {
        Remove-Item -LiteralPath $releaseDir -Recurse -Force -ErrorAction SilentlyContinue
        $build = Join-Path $tmp "build"
        Remove-Item -LiteralPath $build -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force -Path $releaseDir, $build | Out-Null
        Set-Content -LiteralPath (Join-Path $build "figcraft.exe") -Value "fake $ZipCommit"
        if ($ZipCommit) { Set-Content -LiteralPath (Join-Path $build "fork-commit.txt") -Value $ZipCommit -NoNewline }
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [System.IO.Compression.ZipFile]::CreateFromDirectory($build, (Join-Path $releaseDir "FigCraft-fork-win-x64.zip"))
        Set-Content -LiteralPath (Join-Path $releaseDir "commit.txt") -Value $Commit -NoNewline
        Copy-Item -LiteralPath $launcher -Destination $releaseDir
    }
    function Invoke-Launcher([string]$ApiUrl, [string[]]$More) {
        $ErrorActionPreference = "Continue"
        & (Join-Path $PSHOME "powershell.exe") -NoProfile -ExecutionPolicy Bypass -File $launcher -NoLaunch -Quiet -Source $releaseDir -Api $ApiUrl @More 2>$null | Out-Null
        return $LASTEXITCODE
    }
    function Get-DryRun([string]$ApiUrl) {
        return (& (Join-Path $PSHOME "powershell.exe") -NoProfile -ExecutionPolicy Bypass -File $launcher -NoLaunch -Quiet -DryRun -Source $releaseDir -Api $ApiUrl | Out-String)
    }
    function Get-Installed { if (Test-Path (Join-Path $forkDir "installed-commit")) { return (Get-Content -Raw (Join-Path $forkDir "installed-commit")).Trim() } return "" }
    function Get-InstalledExe { return (Get-Content -Raw (Join-Path $forkDir "app\figcraft.exe")) }
    $closed = "http://127.0.0.1:9"

    New-Release $A $B
    Check "first install, zip of another commit: refused" (((Invoke-Launcher $closed) -ne 0) -and -not (Get-Installed) -and -not (Test-Path (Join-Path $forkDir "app\figcraft.exe")))
    New-Release $A ""
    Check "first install, zip without its commit: refused" (((Invoke-Launcher $closed) -ne 0) -and -not (Get-Installed))
    New-Release $A $A
    Check "first install, matching zip: installed" (((Invoke-Launcher $closed) -eq 0) -and ((Get-Installed) -eq $A))
    $out = Get-DryRun $closed
    Check "same build: dry run says no update" ($out -match "installed $A; release $A; running False; would update: False")
    Check "same build: nothing reinstalled" (((Invoke-Launcher $closed) -eq 0) -and ((Get-Installed) -eq $A))
    New-Release $B $B
    $out = Get-DryRun $closed
    Check "dry run: says no update without GitHub, changes nothing" (($out -match "would update: False") -and ((Get-Installed) -eq $A))
    Check "other release, GitHub unreachable: installed build kept" (((Invoke-Launcher $closed) -eq 0) -and ((Get-Installed) -eq $A) -and ((Get-InstalledExe) -match $A))
    Check "the refusal is logged" ((Get-Content -Raw (Join-Path $forkDir "launcher.log")) -match "no update: $B is not newer than the installed $A")

    # A stand-in GitHub on 127.0.0.1 that gives one compare answer to every request.
    function Start-FakeGitHub([string]$Status) {
        $probe = New-Object System.Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0
        $probe.Start(); $port = $probe.LocalEndpoint.Port; $probe.Stop()
        $script:Server = Start-Job -ArgumentList $port, $Status -ScriptBlock {
            param($port, $status)
            $l = New-Object System.Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), $port
            $l.Start()
            while ($true) {
                $c = $l.AcceptTcpClient()
                try {
                    $s = $c.GetStream()
                    $r = New-Object System.IO.StreamReader($s)
                    while ($r.ReadLine()) {}
                    $body = [Text.Encoding]::UTF8.GetBytes("{""status"":""$status""}")
                    $head = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: application/json`r`nContent-Length: $($body.Length)`r`nConnection: close`r`n`r`n")
                    $s.Write($head, 0, $head.Length); $s.Write($body, 0, $body.Length); $s.Flush()
                } finally { $c.Close() }
            }
        }
        $url = "http://127.0.0.1:$port"
        for ($i = 0; $i -lt 100; $i++) {
            try { $t = New-Object System.Net.Sockets.TcpClient; $t.Connect("127.0.0.1", $port); $t.Close(); return $url } catch { Start-Sleep -Milliseconds 200 }
        }
        throw "the stand-in GitHub did not start"
    }
    function Stop-FakeGitHub { if ($script:Server) { Stop-Job $script:Server; Remove-Job $script:Server -Force; $script:Server = $null } }

    # Older: GitHub says the release is behind the installed build.
    $api = Start-FakeGitHub "behind"
    $out = Get-DryRun $api
    Check "older build (GitHub: behind): dry run says no update" ($out -match "installed $A; release $B; running False; would update: False")
    Check "older build (GitHub: behind): installed build kept" (((Invoke-Launcher $api) -eq 0) -and ((Get-Installed) -eq $A) -and ((Get-InstalledExe) -match $A))
    Stop-FakeGitHub

    # Newer: GitHub says the release is ahead of the installed build.
    $api = Start-FakeGitHub "ahead"
    $out = Get-DryRun $api
    Check "newer build (GitHub: ahead): dry run says update" ($out -match "installed $A; release $B; running False; would update: True")
    Check "newer build (GitHub: ahead): updated" (((Invoke-Launcher $api) -eq 0) -and ((Get-Installed) -eq $B) -and ((Get-InstalledExe) -match $B))
    Check "newer build: launcher refreshed from the release" (Test-Path (Join-Path $forkDir "launcher.ps1"))
    New-Release $C $B
    Check "newer release whose zip is another build: refused, installed build kept" (((Invoke-Launcher $api) -ne 0) -and ((Get-Installed) -eq $B) -and ((Get-InstalledExe) -match $B))
    Stop-FakeGitHub

    if ($Live) {
        # Two commits of the fork's main: 6c3dd72 (FigCraft 0.20.0) is an ancestor of 291acbac.
        $old = "6c3dd728d17319723d46a38995dbb033bc0dd618"
        $new = "291acbac11bf1caa517296935570d7ca8755f5d0"
        $Api = "https://api.github.com/repos/eliasx45/figcraft"
        Remove-Item Function:\Get-CommitOrder
        . $launcher -NoLaunch -Quiet -Source $tmp
        Check "live: newer main build allowed" (Test-UpdateAllowed $old $new).Ok
        $back = Test-UpdateAllowed $new $old
        Check "live: older main build refused ($($back.Why))" (-not $back.Ok)
    }
} finally {
    if ($script:Server) { Stop-Job $script:Server; Remove-Job $script:Server -Force }
    $env:LOCALAPPDATA = $realLocalAppData
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Failures) { Write-Host "$($script:Failures) failed"; exit 1 }
Write-Host "all passed"
exit 0
