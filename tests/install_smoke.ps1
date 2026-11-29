param([Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('Ae Studio install test ' + [guid]::NewGuid())
$program = Join-Path $root 'Program Files'
$env:AE_LAUNCHER_DATA = Join-Path $root 'User Data'
$setup = (Resolve-Path $Installer).Path
function Run-Checked([string]$file,[string]$arguments) {
    $process = Start-Process -FilePath $file -ArgumentList $arguments -PassThru
    if (-not $process.WaitForExit(120000)) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        throw "$file timed out after 120 seconds"
    }
    if ($process.ExitCode -ne 0) { throw "$file exited with code $($process.ExitCode)" }
}
try {
    Run-Checked $setup "/S /D=$program"
    $app = Join-Path $program 'AeStudio.exe'
    if (-not (Test-Path -LiteralPath (Join-Path $program 'DRZCollective.ico'))) {
        throw 'DRZ Collective icon was missing from the installed application'
    }
    if (-not (Test-Path -LiteralPath (Join-Path $program 'licenses\PlusJakartaSans-OFL.txt'))) {
        throw 'The bundled font license was missing from the installed application'
    }
    # Exercise both execution modes without launching external services.
    Run-Checked $app '--check'
    Run-Checked $app '--mock --check'
    Run-Checked $app '--check'
    $workspace = Join-Path $env:AE_LAUNCHER_DATA 'Workspace'
    $workspaceData = Join-Path $workspace 'Projects'
    $profile = Join-Path $workspace 'workspace.json'
    $project = (New-Item -ItemType Directory -Path (Join-Path $root 'Other Game')).FullName
    $vault = (New-Item -ItemType Directory -Path (Join-Path $root 'Other Vault')).FullName
    $initialCount = @(Get-ChildItem -Directory -LiteralPath $workspaceData).Count
    @{ project = $project; vault = $vault } | ConvertTo-Json | Set-Content -LiteralPath $profile -Encoding utf8NoBOM
    Run-Checked $app '--check'
    if (@(Get-ChildItem -Directory -LiteralPath $workspaceData).Count -ne ($initialCount + 1)) {
        throw 'The saved workspace did not get an isolated data directory'
    }
    @{ project = ('\\?\' + $project); vault = ('\\?\' + $vault) } | ConvertTo-Json | Set-Content -LiteralPath $profile -Encoding utf8NoBOM
    Run-Checked $app '--check'
    if (@(Get-ChildItem -Directory -LiteralPath $workspaceData).Count -ne ($initialCount + 1)) {
        throw 'A verbatim Windows path changed the workspace identity'
    }
    $python = Join-Path $program 'runtime\python.exe'
    Run-Checked $python '-I -c "import json, ssl, sqlite3, subprocess; print(ssl.OPENSSL_VERSION)"'
    $note = Join-Path $env:AE_LAUNCHER_DATA 'Workspace\Vault\installer-verification.md'
    Set-Content -LiteralPath $note -Value 'Preserve workspace data on uninstall.'
    Run-Checked (Join-Path $program 'Uninstall.exe') '/S'
    for ($attempt=0; $attempt -lt 50 -and (Test-Path $app); $attempt++) { Start-Sleep -Milliseconds 100 }
    if ((Test-Path $app) -or -not (Test-Path -LiteralPath $note) -or
        (Get-Content -LiteralPath $note -Raw).Trim() -ne 'Preserve workspace data on uninstall.') {
        throw 'Uninstall did not remove the app or preserve the vault'
    }
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:AE_LAUNCHER_DATA -ErrorAction SilentlyContinue
}
