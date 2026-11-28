# Run locally on Windows. No secrets are printed, saved to the repo, or sent over the network.
$ErrorActionPreference='Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Windows DPAPI is required.' }
if ((Read-Host 'Confirm Workers Free plan and no paid billing for this use. Type YES') -cne 'YES') { throw 'Cloudflare not enabled.' }
$account=(Read-Host 'Cloudflare Account ID (32 hexadecimal characters)').Trim()
if ($account -notmatch '^[a-fA-F0-9]{32}$') { throw 'Invalid account ID.' }
$secret=Read-Host 'Cloudflare API token' -AsSecureString
try {
  if ($secret.Length -lt 12 -or $secret.Length -gt 512) { throw 'Invalid token length.' }
  $dir=Join-Path $env:LOCALAPPDATA 'AeStudio\credentials'
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $secret | ConvertFrom-SecureString | Set-Content -LiteralPath (Join-Path $dir 'cloudflare.dpapi')
  Set-Content -LiteralPath (Join-Path $dir 'cloudflare-account.txt') -Value $account
} finally { $secret.Dispose() }
Write-Host 'Saved locally using Windows DPAPI. Token permissions and billing have not been verified.'
Write-Host 'Launch: .\Launch-AeStudio.ps1 -Live -Cloudflare'
