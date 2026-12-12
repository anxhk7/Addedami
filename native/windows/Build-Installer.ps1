[CmdletBinding()]
param(
    [string]$MakeNsis,
    [switch]$Test
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if (-not $MakeNsis) {
    $command = Get-Command makensis.exe -CommandType Application -ErrorAction SilentlyContinue
    if ($command) {
        $MakeNsis = $command.Source
    } else {
        $MakeNsis = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'NSIS\makensis.exe'
    }
}
if (-not (Test-Path -LiteralPath $MakeNsis -PathType Leaf)) {
    throw 'Install NSIS 3 or pass -MakeNsis with the full path to makensis.exe.'
}
$compiler = (Resolve-Path -LiteralPath $MakeNsis).Path
$native = Split-Path -Parent $PSScriptRoot
$target = 'x86_64-pc-windows-msvc'
$payload = Join-Path $native "target\$target\release\addedami.exe"
$dist = Join-Path $native 'target\installer'

# Limit static CRT linkage to the packaged executable and its target dependencies.
$previous = $env:RUSTFLAGS
$encoded = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $native
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    $env:RUSTFLAGS = '-Ctarget-feature=+crt-static'
    cargo build --release --locked --target $target --target-dir target
    if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed.' }
} finally {
    $env:RUSTFLAGS = $previous
    $env:CARGO_ENCODED_RUSTFLAGS = $encoded
    Pop-Location
}

$info = (Get-Item -LiteralPath $payload).VersionInfo
$version = $info.ProductVersion
if ($info.ProductName -ne 'Addedami Native Preview' -or $version -notmatch '^\d+\.\d+\.\d+([-+][0-9a-zA-Z.+-]+)?$') {
    throw 'The executable is missing preview version information.'
}
$fileVersion = "$($info.FileMajorPart).$($info.FileMinorPart).$($info.FileBuildPart).$($info.FilePrivatePart)"
$scriptFile = Join-Path $PSScriptRoot 'installer.nsi'
$defines = @("/DPAYLOAD=$payload", "/DVERSION=$version", "/DFILE_VERSION=$fileVersion")

function New-PreviewInstaller([string]$OutputFile, [string]$TestId) {
    $options = $defines + "/DOUTPUT=$OutputFile"
    if ($TestId) { $options += "/DTEST_ID=$TestId" }
    & $compiler /V2 /WX /NOCONFIG @options $scriptFile
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $OutputFile -PathType Leaf)) {
        throw 'NSIS failed to build the preview installer.'
    }
}

[void][IO.Directory]::CreateDirectory($dist)
$name = "Addedami-Native-Preview-$version-x64-Setup.exe"
$setup = Join-Path $dist $name
New-PreviewInstaller $setup
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
# Use LF so sha256sum on the Linux publishing runner reads the exact filename.
[IO.File]::WriteAllText("$setup.sha256", "$hash  $name`n", [Text.Encoding]::ASCII)
Write-Output "Installer $setup"
Write-Output "SHA256 $hash"

if ($Test) {
    $id = [guid]::NewGuid().ToString('N')
    $probe = Join-Path $native "target\installer-test-$id.exe"
    try {
        New-PreviewInstaller $probe $id
        & (Join-Path $PSScriptRoot 'Test-Installer.ps1') -TestId $id -Setup $probe -Payload $payload
    } finally {
        if (Test-Path -LiteralPath $probe) { Remove-Item -LiteralPath $probe }
    }
}
