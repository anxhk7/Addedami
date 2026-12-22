# Called by Build-Installer.ps1 -Test with an isolated installer identity.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{32}$')][string]$TestId,
    [Parameter(Mandatory)][string]$Setup,
    [Parameter(Mandatory)][string]$Payload
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$name = "Addedami Test $TestId"
$folder = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) "Programs\$name"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AddedamiNative Test $TestId"
$app = Join-Path $folder 'addedami.exe'
$uninstall = Join-Path $folder 'Uninstall.exe'
$license = Join-Path $folder 'LICENSE.txt'
$marker = Join-Path $folder 'unrelated.txt'
$expected = (Get-FileHash -LiteralPath $Payload).Hash
$version = (Get-Item -LiteralPath $Payload).VersionInfo.ProductVersion

function Invoke-Setup([string]$File, [int]$ExpectedExit = 0) {
    $process = Start-Process -FilePath $File -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
    if ($process.ExitCode -ne $ExpectedExit) { throw "$File exited with $($process.ExitCode), expected $ExpectedExit" }
}

function Wait-Unlocked {
    for ($try = 1; ; $try++) {
        try {
            [IO.File]::Open($app, 'Open', 'Read', 'None').Dispose()
            break
        } catch {
            if ($try -ge 40) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}

function Assert-Installed {
    if ((Get-FileHash -LiteralPath $app).Hash -ne $expected) { throw 'Installed executable differs from the release build.' }
    if (-not (Test-Path -LiteralPath $license)) { throw 'License missing.' }
    $entry = Get-ItemProperty -LiteralPath $key
    if ($entry.DisplayName -ne $name -or $entry.DisplayVersion -ne $version -or
        $entry.InstallLocation -ne $folder -or $entry.UninstallString -ne ('"' + $uninstall + '"') -or
        $entry.QuietUninstallString -ne ('"' + $uninstall + '" /S')) {
        throw 'Installed apps registration is incorrect.'
    }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if ($link.TargetPath -ne $app -or $link.WorkingDirectory -ne $folder -or $link.Arguments) {
        throw 'Start menu shortcut is incorrect.'
    }
    $errors = [IO.Path]::GetTempFileName()
    try {
        $check = Start-Process -FilePath $app -ArgumentList '--check-migration' -WindowStyle Hidden -PassThru -RedirectStandardError $errors
        # Windows PowerShell only keeps the exit code of a process whose handle was read.
        $null = $check.Handle
        if (-not $check.WaitForExit(30000)) { throw 'Installed migration check timed out.' }
        if ($check.ExitCode -ne 0) {
            $reason = Get-Content -LiteralPath $errors -Raw -Encoding UTF8
            throw "Installed migration check failed with exit code $($check.ExitCode). $reason"
        }
    } finally {
        Remove-Item -LiteralPath $errors -ErrorAction SilentlyContinue
    }
    # Windows or antivirus can hold the exe for a moment after the check exits;
    # the steps that follow lock, replace or delete it.
    Wait-Unlocked
}

if ((Get-Item -LiteralPath $Setup).VersionInfo.ProductName -ne $name) {
    throw 'Refusing to run a non-test installer.'
}
foreach ($item in @($folder, $shortcut, $key)) {
    if (Test-Path -LiteralPath $item) { throw "Test location already exists at $item" }
}

try {
    Invoke-Setup $Setup
    Assert-Installed
    Set-Content -LiteralPath $marker -Value $TestId -Encoding Ascii
    $lock = [IO.File]::Open($app, 'Open', 'Read', 'None')
    try {
        Invoke-Setup $Setup 1
    } finally {
        $lock.Dispose()
    }
    Assert-Installed
    Set-Content -LiteralPath $license -Value 'Repair test' -Encoding Ascii
    Invoke-Setup $Setup
    Assert-Installed
    if ((Get-FileHash -LiteralPath $license).Hash -ne (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot '..\..\LICENSE')).Hash) {
        throw 'Reinstall did not restore the license.'
    }
    $lock = [IO.File]::Open($app, 'Open', 'Read', 'None')
    $update = $null
    try {
        $update = Start-Process -FilePath $Setup -ArgumentList @('/S', '/update') -WindowStyle Hidden -PassThru
        Start-Sleep -Milliseconds 1000
    } finally {
        $lock.Dispose()
    }
    try {
        if (-not $update.WaitForExit(30000)) { throw 'Update setup timed out.' }
        if ($update.ExitCode -ne 0) { throw "$Setup /update exited with $($update.ExitCode), expected 0" }
        if ((Get-FileHash -LiteralPath $app).Hash -ne $expected) {
            throw 'Updated executable differs from the release build.'
        }
        for ($try = 1; $try -le 20; $try++) {
            $started = @(Get-Process -Name 'addedami' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $app })
            if ($started.Count -gt 0) { break }
            Start-Sleep -Milliseconds 100
        }
        if ($started.Count -eq 0) { throw 'Update setup did not start the installed app.' }
    } finally {
        Get-Process -Name 'addedami' -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq $app } |
            Stop-Process -Force -ErrorAction SilentlyContinue
        Wait-Unlocked
    }
} finally {
    if (Test-Path -LiteralPath $uninstall) { Invoke-Setup $uninstall }
}

Invoke-Setup $Setup 1
foreach ($item in @($app, $uninstall, $license, $shortcut, $key)) {
    if (Test-Path -LiteralPath $item) { throw "Uninstall left $item" }
}
if ((Get-Content -LiteralPath $marker) -ne $TestId) { throw 'Uninstall disturbed an unrelated file.' }
Remove-Item -LiteralPath $marker
[IO.Directory]::Delete($folder, $false)
Write-Output 'Install, migration, rollback, Start menu, Installed apps, file lock, reinstall, update, uninstall and folder conflict checks passed.'
