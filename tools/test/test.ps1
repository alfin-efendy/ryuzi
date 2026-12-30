#Requires -Version 7.0
<#
.SYNOPSIS
  Builds and tests Ryuzi in a Visual Studio developer environment.

.DESCRIPTION
  A plain pwsh session cannot build this crate: bindgen (btls-sys through
  wreq) needs the MSVC header paths that only a developer shell sets, and a
  fresh BoringSSL configure fails on Windows with CMake 4.x (see
  tools/cmake/no-asm-toolchain.cmake). The test suite also refuses a test
  root inside the home directory. This script finds Visual Studio with
  vswhere, enters its developer shell, points CMake at the checked-in
  toolchain file, and defaults the test root to a sibling of this package
  (outside the home directory on a typical checkout). Utility arguments are
  passed to `cargo test`; with none, the default lane runs.

.EXAMPLE
  ./tools/test/test.ps1
  ./tools/test/test.ps1 --test print_interrupt -- --test-threads=1
#>
# Arguments are parsed by hand: a leading non-dash argument is the test root
# override, everything else goes to `cargo test`. (A param block would bind
# cargo's own `--no-fail-fast` to the first positional parameter instead.)
$TestRoot = $env:RYUZI_TEST_ROOT
$Passthrough = @($args)
if ($Passthrough.Count -gt 0 -and -not ([string]$Passthrough[0]).StartsWith('-')) {
    $TestRoot = [string]$Passthrough[0]
    $Passthrough = if ($Passthrough.Count -gt 1) { $Passthrough[1..($Passthrough.Count - 1)] } else { @() }
}
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath | Select-Object -First 1
if (-not $vs) { throw 'Visual Studio with C++ tools was not found (vswhere).' }
& (Join-Path $vs 'Common7\Tools\Launch-VsDevShell.ps1') -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null

$env:CMAKE_TOOLCHAIN_FILE = Join-Path $root 'tools\cmake\no-asm-toolchain.cmake'
if (-not $TestRoot) {
    $TestRoot = Join-Path (Split-Path $root -Parent) 'ryuzi-test-root'
}
$env:RYUZI_TEST_ROOT = $TestRoot
if (-not $env:TEMP -or $env:TEMP.StartsWith($HOME)) { $env:TEMP = Join-Path $TestRoot 'tmp' }
if (-not $env:TMP -or $env:TMP.StartsWith($HOME)) { $env:TMP = $env:TEMP }
New-Item -ItemType Directory -Force -Path $env:TEMP | Out-Null

if ($Passthrough) {
    cargo test --locked @Passthrough
} else {
    cargo test --locked --no-fail-fast
}
exit $LASTEXITCODE
