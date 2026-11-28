param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('Ae Studio install test ' + [guid]::NewGuid())
$program = Join-Path $root 'Program Files'
$env:AE_LAUNCHER_DATA = Join-Path $root 'User Data'
$setup = (Resolve-Path $Installer).Path
function Run-Checked([string]$file,[string]$arguments) {
    $process = Start-Process -FilePath $file -ArgumentList $arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$file exited with code $($process.ExitCode)" }
}
try {
    Run-Checked $setup "/S /D=$program"
    $app = Join-Path $program 'AeStudio.exe'
    # Exercise both execution modes without launching external services.
    Run-Checked $app '--check'
    Run-Checked $app '--mock --check'
    Run-Checked $app '--check'
    $python = Join-Path $program 'runtime\python.exe'
    & $python -I -c 'import json, ssl, sqlite3, subprocess; print(ssl.OPENSSL_VERSION)'
    if ($LASTEXITCODE -ne 0) { throw 'Bundled Python runtime check failed' }
    Run-Checked (Join-Path $program 'Uninstall.exe') '/S'
    for ($attempt=0; $attempt -lt 50 -and (Test-Path $app); $attempt++) { Start-Sleep -Milliseconds 100 }
    if ((Test-Path $app) -or -not (Test-Path (Join-Path $env:AE_LAUNCHER_DATA 'Workspace\Vault'))) {
        throw 'Uninstall did not remove the app or preserve the vault'
    }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:AE_LAUNCHER_DATA -ErrorAction SilentlyContinue
}
