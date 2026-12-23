# Builds the Moonshine C ABI test fixture as a 64-bit Windows DLL with the MSVC compiler.
# Usage: ./native-host/tests/build-moonshine-stub-windows.ps1 -OutputPath <path to .dll>
param(
  [Parameter(Mandatory = $true)]
  [string] $OutputPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$source = Join-Path $PSScriptRoot 'fixtures/moonshine_stub.c'
if (-not (Test-Path -LiteralPath $source)) {
  throw "The Moonshine test fixture is missing: $source"
}

# vswhere ships with every Visual Studio installation, including the hosted Windows runners.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) {
  throw "vswhere.exe was not found at $vswhere"
}
$installation = & $vswhere -latest -products '*' -requires 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' -property installationPath
if (-not $installation) {
  throw 'No Visual Studio installation with the x64 C++ tools was found.'
}
$devShell = Join-Path $installation 'VC/Auxiliary/Build/vcvars64.bat'
if (-not (Test-Path -LiteralPath $devShell)) {
  throw "vcvars64.bat was not found at $devShell"
}

$output = [System.IO.Path]::GetFullPath($OutputPath)
$folder = Split-Path -Parent $output
New-Item -ItemType Directory -Force -Path $folder | Out-Null
$objects = Join-Path $folder 'moonshine-stub-obj'
New-Item -ItemType Directory -Force -Path $objects | Out-Null

# Load the x64 compiler environment, then compile with warnings treated as errors.
$command = "`"$devShell`" >nul && cl.exe /nologo /std:c11 /W3 /WX /LD /Fo`"$objects\\`" `"$source`" /Fe`"$output`""
& cmd.exe /d /s /c $command
if ($LASTEXITCODE -ne 0) {
  throw "cl.exe failed with exit code $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $output)) {
  throw "The fixture DLL was not produced at $output"
}
Write-Host "Built $output"
