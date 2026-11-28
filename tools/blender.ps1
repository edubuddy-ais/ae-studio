param([Parameter(Mandatory=$true)][string]$Scene,[ValidateSet('inspect','glb','fbx')][string]$Mode='glb',[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
$exe=$env:AE_BLENDER_EXE
if (-not $exe) { $cmd=Get-Command blender.exe -ErrorAction SilentlyContinue; if ($cmd) {$exe=$cmd.Source} }
if (-not $exe) { $exe=Get-ChildItem "$env:ProgramFiles\Blender Foundation\Blender*\blender.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName }
if (-not $exe -or -not (Test-Path -LiteralPath $exe)) { throw 'Set AE_BLENDER_EXE to your installed blender.exe.' }
$src=(Resolve-Path -LiteralPath $Scene).Path
$dest=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
& $exe --background --disable-autoexec $src --python-exit-code 1 --python (Join-Path $PSScriptRoot 'blender_bridge.py') -- $Mode $dest
if ($LASTEXITCODE -ne 0) {throw 'Blender export failed'}
