$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows is required for DPAPI.' }
$path = Join-Path $env:LOCALAPPDATA 'NEXUS-AI\groq.dpapi'
New-Item -ItemType Directory -Path (Split-Path -Parent $path) -Force | Out-Null
$secure = Read-Host 'Enter your Groq API key' -AsSecureString
try { $secure | ConvertFrom-SecureString | Set-Content -LiteralPath $path -Encoding ASCII -NoNewline }
finally { $secure.Dispose() }
Write-Host 'Groq key saved using Windows user-bound DPAPI. Run start.ps1 -Groq after building NEXUS.'
