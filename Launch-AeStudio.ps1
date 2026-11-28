param([switch]$Mock,[switch]$Groq,[switch]$Live,[switch]$Cloudflare)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if (-not ($Mock -xor $Live)) { throw 'Choose exactly one: -Mock or -Live.' }
if ($Groq -and -not $Live) { throw '-Groq requires -Live.' }
if ($Cloudflare -and -not $Live) { throw '-Cloudflare requires -Live.' }
$sessionVariables = @('NEXUS_DATA','NEXUS_PROJECT','NEXUS_KNOWLEDGE','NEXUS_VAULT','NEXUS_PORT','NEXUS_MOCK','AE_LOCAL_API_KEY','GROQ_API_KEY','NEXUS_GROQ_FREE_ONLY_CONFIRMED','NEXUS_REVIEWER_ROUTE','CLOUDFLARE_API_TOKEN','CLOUDFLARE_ACCOUNT_ID','AE_CLOUDFLARE_FREE_ONLY_CONFIRMED','AE_LIGHT_WORKER_ROUTE')
$previous = @{}
foreach ($name in $sessionVariables) { $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$server=$null
try {
  if ($Mock) {
    $env:NEXUS_DATA = Join-Path $PSScriptRoot 'data-mock'
    $env:NEXUS_PROJECT = Join-Path $env:NEXUS_DATA 'workspace'
    $env:NEXUS_VAULT = Join-Path $env:NEXUS_DATA 'vault'
    $env:NEXUS_KNOWLEDGE = Join-Path $env:NEXUS_DATA 'knowledge'
  } elseif (-not $env:NEXUS_DATA) { $env:NEXUS_DATA = Join-Path $PSScriptRoot 'data' }
  $env:NEXUS_DATA=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($env:NEXUS_DATA)
  New-Item -ItemType Directory -Force $env:NEXUS_DATA | Out-Null
  if (-not $env:NEXUS_PROJECT) { $env:NEXUS_PROJECT=Join-Path $env:NEXUS_DATA 'workspace' }
  if (-not $env:NEXUS_KNOWLEDGE) { $env:NEXUS_KNOWLEDGE=Join-Path $PSScriptRoot 'knowledge' }
  if ($Mock -and -not (Test-Path -LiteralPath $env:NEXUS_KNOWLEDGE)) {
    Copy-Item -Recurse -LiteralPath (Join-Path $PSScriptRoot 'knowledge') -Destination $env:NEXUS_KNOWLEDGE
  }
  if (-not $env:NEXUS_VAULT) {
    $env:NEXUS_VAULT=Join-Path $env:NEXUS_DATA 'vault'
  }
  if (-not (Test-Path -LiteralPath $env:NEXUS_VAULT)) { Copy-Item -Recurse -LiteralPath (Join-Path $env:NEXUS_KNOWLEDGE 'vault') -Destination $env:NEXUS_VAULT }
  if (-not $env:NEXUS_PORT) { $env:NEXUS_PORT='47831' }
  $backend=Join-Path $PSScriptRoot 'target\release\nexus-backend.exe'
  $desktop=Join-Path $PSScriptRoot 'target\release\ae-studio.exe'
  if (-not (Test-Path $backend) -or -not (Test-Path $desktop)) { throw 'Run Install-AeStudio.ps1 first.' }
  $localKeyFile=Join-Path $env:NEXUS_DATA 'desktop-key.dpapi'
  if (-not (Test-Path $localKeyFile)) {
   $lines=& $backend key-create desktop
   if ($LASTEXITCODE -ne 0) { throw 'Could not create local key.' }
   $k=$lines[-1]; if ($k -notmatch '^nx_local_[0-9a-f]{64}$') { throw 'Unexpected local key output.' }
   ConvertTo-SecureString -String $k -AsPlainText -Force | ConvertFrom-SecureString | Set-Content -LiteralPath $localKeyFile
   Remove-Variable k,lines
  }
  function Read-PrivateKey([string]$file) {
   $secure=Get-Content -LiteralPath $file -Raw | ConvertTo-SecureString
   $ptr=[Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
   try { [Runtime.InteropServices.Marshal]::PtrToStringBSTR($ptr) }
   finally { [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($ptr);$secure.Dispose() }
  }
  $env:AE_LOCAL_API_KEY=Read-PrivateKey $localKeyFile
  $env:NEXUS_MOCK=if ($Mock) {'1'} else {'0'}
  if ($Groq) {
   if ((Read-Host 'Verify Groq free plan, no paid billing. Type YES') -cne 'YES') {throw 'Groq not enabled.'}
   $env:GROQ_API_KEY=Read-PrivateKey (Join-Path $env:LOCALAPPDATA 'NEXUS-AI\groq.dpapi')
   $env:NEXUS_GROQ_FREE_ONLY_CONFIRMED='1';$env:NEXUS_REVIEWER_ROUTE='groq'
  } else { $env:NEXUS_REVIEWER_ROUTE='freellmapi' }
  if ($Cloudflare) {
    $cfDir=Join-Path $env:LOCALAPPDATA 'AeStudio\credentials'
    $cfToken=Join-Path $cfDir 'cloudflare.dpapi'
    $cfAccount=Join-Path $cfDir 'cloudflare-account.txt'
    if (-not (Test-Path -LiteralPath $cfToken) -or -not (Test-Path -LiteralPath $cfAccount)) { throw 'Run Set-CloudflareKey.ps1 first.' }
    $env:CLOUDFLARE_ACCOUNT_ID=(Get-Content -LiteralPath $cfAccount -Raw).Trim()
    if ($env:CLOUDFLARE_ACCOUNT_ID -notmatch '^[a-fA-F0-9]{32} Configure vision model IDs explicitly in your private session.
 $server=Start-Process -FilePath $backend -ArgumentList 'serve' -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -PassThru
 $ready=$false
 for ($i=0;$i -lt 40;$i++) {
   if ($server.HasExited) {throw 'Backend exited. Run start.ps1 in a terminal to diagnose.'}
   try { $h=@{Authorization="Bearer $env:AE_LOCAL_API_KEY"};$v=Invoke-RestMethod -Uri "http://127.0.0.1:$($env:NEXUS_PORT)/v1/project" -Headers $h -TimeoutSec 2;if ($v.mock -eq [bool]$Mock) {$ready=$true;break} } catch {}
   Start-Sleep -Milliseconds 250
 }
 if (-not $ready) {throw 'Backend authentication or startup failed.'}
 $ui=Start-Process -FilePath $desktop -WorkingDirectory $PSScriptRoot -PassThru
 $ui.WaitForExit()
 # Ask to pause new work. Active external helpers may still need to be stopped manually.
 try {Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$($env:NEXUS_PORT)/v1/emergency-stop" -Headers $h -ContentType 'application/json' -Body '{}' -TimeoutSec 3 | Out-Null;Start-Sleep -Seconds 2} catch {}
} finally {
 if ($server -and -not $server.HasExited) {Stop-Process -Id $server.Id -ErrorAction SilentlyContinue}
 foreach ($name in $sessionVariables) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
}
) { throw 'Invalid Cloudflare account ID.' }
    $env:CLOUDFLARE_API_TOKEN=Read-PrivateKey $cfToken
    $env:AE_CLOUDFLARE_FREE_ONLY_CONFIRMED='1'
    $env:AE_LIGHT_WORKER_ROUTE='ae'
  }
  # No implicit paid fallback. Configure vision model IDs explicitly in your private session.
 $server=Start-Process -FilePath $backend -ArgumentList 'serve' -WorkingDirectory $PSScriptRoot -WindowStyle Hidden -PassThru
 $ready=$false
 for ($i=0;$i -lt 40;$i++) {
   if ($server.HasExited) {throw 'Backend exited. Run start.ps1 in a terminal to diagnose.'}
   try { $h=@{Authorization="Bearer $env:AE_LOCAL_API_KEY"};$v=Invoke-RestMethod -Uri "http://127.0.0.1:$($env:NEXUS_PORT)/v1/project" -Headers $h -TimeoutSec 2;if ($v.mock -eq [bool]$Mock) {$ready=$true;break} } catch {}
   Start-Sleep -Milliseconds 250
 }
 if (-not $ready) {throw 'Backend authentication or startup failed.'}
 $ui=Start-Process -FilePath $desktop -WorkingDirectory $PSScriptRoot -PassThru
 $ui.WaitForExit()
 # Ask to pause new work. Active external helpers may still need to be stopped manually.
 try {Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$($env:NEXUS_PORT)/v1/emergency-stop" -Headers $h -ContentType 'application/json' -Body '{}' -TimeoutSec 3 | Out-Null;Start-Sleep -Seconds 2} catch {}
} finally {
 if ($server -and -not $server.HasExited) {Stop-Process -Id $server.Id -ErrorAction SilentlyContinue}
 foreach ($name in $sessionVariables) { [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process') }
}
