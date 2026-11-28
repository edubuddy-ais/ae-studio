param([switch]$Mock)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust from https://rustup.rs/ and the Windows C++ Build Tools, then reopen PowerShell.' }
cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
Write-Host 'Build complete. Generate your own local API key:'
$previousMode = $env:NEXUS_MOCK
try {
  $env:NEXUS_MOCK = if ($Mock) { '1' } else { '0' }
  & .\target\release\nexus-backend.exe key-create desktop
  if ($LASTEXITCODE -ne 0) { throw 'API key creation failed.' }
} finally {
  $env:NEXUS_MOCK = $previousMode
}
Write-Host 'Save the displayed key privately. Use the same -Mock flag and data directory when running start.ps1.'
