[CmdletBinding()]
param([switch]$DesktopTest)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
if ($env:OS -ne "Windows_NT" -or ![Environment]::Is64BitOperatingSystem) {throw 'Windows x64 required'}
foreach ($name in 'rustup','cargo','node','npm.cmd') {Get-Command $name | Out-Null}
function Invoke-LousinTool([string]$Tool,[string[]]$Arguments) {
 & $Tool @Arguments
 if ($LASTEXITCODE -ne 0) {throw "$Tool $Arguments failed ($LASTEXITCODE)"}
}
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
Invoke-LousinTool rustup @('show','active-toolchain')
Invoke-LousinTool npm.cmd @('ci','--no-fund','--no-audit')
Invoke-LousinTool npm.cmd @('run','lint')
Invoke-LousinTool npm.cmd @('test')
Invoke-LousinTool npm.cmd @('run','build')
Invoke-LousinTool cargo @('fmt','--all','--check')
Invoke-LousinTool cargo @('clippy','--locked','--workspace','--all-targets','--','-D','warnings')
Invoke-LousinTool cargo @('test','--locked','--workspace')
Invoke-LousinTool cargo @('build','--locked','--release')
Invoke-LousinTool npm.cmd @('run','tauri','--','bundle','--bundles','nsis')
if ($DesktopTest) { & "$PSScriptRoot\tests\desktop.ps1" }
& "$PSScriptRoot\scripts\collect.ps1"
