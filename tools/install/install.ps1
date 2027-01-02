#Requires -Version 7.0
<#
.SYNOPSIS
  Installs ryuzi in Cargo's bin folder or removes it, also while ryuzi runs.

.DESCRIPTION
  Windows lets the file of a running program be renamed, but not replaced or
  deleted, so a plain `cargo install` or `cargo uninstall` fails with "Access
  is denied" while any ryuzi runs. This script renames the installed program
  first and puts it back when cargo fails. Renamed programs that no longer run
  are deleted.

  `make install` runs it in the Visual Studio developer shell, after a release
  build, so that ryuzi.exe is missing only for the moment of the copy.
  `make uninstall` runs it with -Uninstall.
#>
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$cargoRoot = $env:CARGO_INSTALL_ROOT ?? $env:CARGO_HOME ?? (Join-Path $env:USERPROFILE '.cargo')
$bin = Join-Path $cargoRoot 'bin'
$program = Join-Path $bin 'ryuzi.exe'

$old = $null
if (Test-Path -LiteralPath $program) {
    $old = "$program.old-$(Get-Date -Format 'yyyyMMddHHmmssfff')"
    Move-Item -LiteralPath $program -Destination $old
}
$code = 1
try {
    if ($Uninstall) {
        # cargo refuses to uninstall a program whose file is missing: give it an empty one to delete.
        if ($old) { New-Item -ItemType File -Path $program | Out-Null }
        cargo uninstall ryuzi
    } else {
        cargo install --locked --path (Join-Path $root 'apps/cli')
    }
    $code = $LASTEXITCODE
} finally {
    # Also after Ctrl+C: never leave the person without a ryuzi.
    if ($old -and $code -ne 0) {
        if ($Uninstall) { Remove-Item -LiteralPath $program -ErrorAction SilentlyContinue }
        if (-not (Test-Path -LiteralPath $program)) { Move-Item -LiteralPath $old -Destination $program }
    }
}
if ($code -ne 0) { exit $code }

# One that still runs cannot be deleted: a later install or uninstall removes it.
Get-ChildItem -LiteralPath $bin -Filter 'ryuzi.exe.old-*' | Remove-Item -ErrorAction SilentlyContinue
$left = @(Get-ChildItem -LiteralPath $bin -Filter 'ryuzi.exe.old-*')
if ($left -and $Uninstall) {
    Write-Host 'ryuzi is still running: close it, then delete what is left of it:'
    $left | ForEach-Object { Write-Host "  $($_.FullName)" }
} elseif ($left) {
    Write-Host 'ryuzi is still running: open sessions keep the old version until you restart them.'
}
exit 0
