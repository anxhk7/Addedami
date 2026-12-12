[CmdletBinding()]
param([string]$Tag)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$native = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $native 'Cargo.toml'
$metadata = cargo metadata --manifest-path $manifest --locked --no-deps --format-version 1
if ($LASTEXITCODE -ne 0) { throw 'Could not read the Rust package version.' }
$package = ($metadata | ConvertFrom-Json).packages | Where-Object name -CEQ 'addedami'
$version = $package.version
if (-not $PSBoundParameters.ContainsKey('Tag')) { $Tag = "v$version" }
if ($Tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+-(beta|rc)\.[1-9][0-9]*$' -or $Tag -cne "v$version") {
    throw "Expected a beta or rc tag matching v$version, got '$Tag'."
}

$notes = Join-Path $native "releases\$Tag.md"
if ([string]::IsNullOrWhiteSpace((Get-Content -LiteralPath $notes -Raw -Encoding UTF8))) {
    throw "Missing release notes for $Tag."
}

$name = "Addedami-Native-Preview-$version-x64-Setup.exe"
$setup = Join-Path $native "target\installer\$name"
$info = (Get-Item -LiteralPath $setup).VersionInfo
if ($info.ProductName -cne 'Addedami Native Preview' -or $info.ProductVersion -cne $version) {
    throw "The installer metadata does not match $Tag."
}
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
$checksum = Get-Content -LiteralPath "$setup.sha256" -Raw -Encoding Ascii
if ($checksum -cne "$hash  $name`n") {
    throw "Incorrect SHA-256 checksum or filename for $name."
}
Write-Output $name
