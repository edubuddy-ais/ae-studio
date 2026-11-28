param([switch]$Mock,[switch]$Groq)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if ($Mock) { $env:NEXUS_MOCK = '1' } else { $env:NEXUS_MOCK = '0' }
if ($Groq -and -not $Mock) {
    $path = Join-Path $env:LOCALAPPDATA 'NEXUS-AI\groq.dpapi'
    if (-not (Test-Path -LiteralPath $path)) { throw 'Run the private Groq setup first, or use the replacement-key setup.' }
    $confirm = Read-Host 'Is your Groq account on the Free plan with no paid usage? Type YES'
    if ($confirm -cne 'YES') { throw 'Direct Groq not enabled.' }
    $secure = Get-Content -LiteralPath $path -Raw | ConvertTo-SecureString
    $ptr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
    try { $env:GROQ_API_KEY = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr) }
    finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr); $secure.Dispose() }
    $env:NEXUS_GROQ_FREE_ONLY_CONFIRMED = '1'
    $env:NEXUS_REVIEWER_ROUTE = 'groq'
} else { $env:NEXUS_REVIEWER_ROUTE = 'freellmapi' }
try { & .\target\release\nexus-backend.exe serve }
finally { Remove-Item Env:GROQ_API_KEY,Env:NEXUS_GROQ_FREE_ONLY_CONFIRMED,Env:NEXUS_REVIEWER_ROUTE -ErrorAction SilentlyContinue }
