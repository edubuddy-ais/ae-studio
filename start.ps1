param([switch]$Mock)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if ($Mock) { $env:NEXUS_MOCK = '1' } else { $env:NEXUS_MOCK = '0' }
& .\target\release\nexus-backend.exe serve
exit $LASTEXITCODE
