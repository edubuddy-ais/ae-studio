param(
    [Parameter(Mandatory)][string]$Installer,
    [string]$Portable,
    [string]$LogDirectory
)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('Ae Studio install test ' + [guid]::NewGuid())
$program = Join-Path $root 'Program Files'
$env:AE_LAUNCHER_DATA = Join-Path $root 'User Data'
$setup = (Resolve-Path $Installer).Path
if (-not $LogDirectory) { $LogDirectory = "$root Logs" }
New-Item -ItemType Directory -Path $LogDirectory -Force | Out-Null
$desktopLink = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'DRZ Collective.lnk'
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'DRZ Collective'
$menuLink = Join-Path $menu 'DRZ Collective.lnk'
$mockLink = Join-Path $menu 'DRZ Collective Mock Workspace.lnk'
$appKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZCollective_is1'
$legacyKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DRZ Collective'
$app = Join-Path $program 'AeStudio.exe'
$icon = Join-Path $program 'DRZCollective.ico'
$shell = New-Object -ComObject WScript.Shell
$installArgs = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$program`""
$uninstallArgs = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'

function Assert-Shortcut([string]$path, [string]$arguments = '') {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing shortcut: $path" }
    $link = $shell.CreateShortcut($path)
    if ($link.TargetPath -ne $app -or $link.Arguments -ne $arguments -or
        $link.WorkingDirectory.TrimEnd('\') -ne $program -or
        $link.IconLocation -notmatch ',\s*0$' -or
        ($link.IconLocation -replace ',\s*0$', '') -ne $icon) {
        throw "Unexpected target, arguments, working directory or icon: $path"
    }
}
function Run-Checked([string]$file, [string]$arguments, [switch]$ExpectFailure) {
    $start = @{ FilePath = $file; PassThru = $true }
    if ($arguments) { $start.ArgumentList = $arguments }
    $process = Start-Process @start
    if (-not $process.WaitForExit(120000)) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        throw "$file timed out after 120 seconds"
    }
    if ($ExpectFailure) {
        if ($process.ExitCode -eq 0) { throw "$file unexpectedly succeeded" }
    } elseif ($process.ExitCode -ne 0) {
        throw "$file exited with code $($process.ExitCode)"
    }
}
if ((Test-Path $appKey) -or (Test-Path $legacyKey) -or (Test-Path $desktopLink) -or (Test-Path $menu)) {
    throw 'The installer smoke test requires a disposable Windows user without DRZ Collective installed'
}
try {
    Run-Checked $setup "$installArgs /LOG=`"$LogDirectory/fresh.log`""
    Assert-Shortcut $desktopLink
    Assert-Shortcut $menuLink
    Assert-Shortcut $mockLink '--mock'
    $registration = Get-ItemProperty -LiteralPath $appKey
    if ($registration.DisplayName -ne 'DRZ Collective' -or
        $registration.DisplayIcon -ne $icon) {
        throw 'Installed Apps did not register the DRZ Collective name and icon'
    }
    $uninstaller = $registration.UninstallString.Trim('"')
    $python = Join-Path $program 'runtime\python.exe'
    # Inno may register the long spelling of a short Windows temp path.
    # Resolve the executable and the expected directory before comparing them.
    $actualUninstallDirectory = & $python -I -B -c 'import pathlib, sys; print(pathlib.Path(sys.argv[1]).resolve(strict=True).parent)' $uninstaller
    if ($LASTEXITCODE -ne 0) { throw 'The registered uninstaller could not be resolved' }
    $expectedUninstallDirectory = & $python -I -B -c 'import pathlib, sys; print(pathlib.Path(sys.argv[1]).resolve(strict=True))' $program
    if ($LASTEXITCODE -ne 0 -or $actualUninstallDirectory -ne $expectedUninstallDirectory) {
        throw 'The registered uninstaller is outside the program directory'
    }
    if (-not (Test-Path -LiteralPath (Join-Path $program 'DRZCollective.ico'))) {
        throw 'DRZ Collective icon was missing from the installed application'
    }
    if (-not (Test-Path -LiteralPath (Join-Path $program 'licenses\PlusJakartaSans-OFL.txt'))) {
        throw 'The bundled font license was missing from the installed application'
    }
    # Exercise both execution modes without launching external services.
    $probeLinkPath = Join-Path $root 'Launch check.lnk'
    Copy-Item -LiteralPath $menuLink -Destination $probeLinkPath
    $probeLink = $shell.CreateShortcut($probeLinkPath)
    $probeLink.Arguments = '--check'
    $probeLink.Save()
    Run-Checked $probeLinkPath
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
    Run-Checked $python '-I -B -c "import json, ssl, sqlite3, subprocess; print(ssl.OPENSSL_VERSION)"'
    $note = Join-Path $env:AE_LAUNCHER_DATA 'Workspace\Vault\installer-verification.md'
    Set-Content -LiteralPath $note -Value 'Preserve workspace data on uninstall.'
    $userFiles = @(Get-ChildItem -LiteralPath $workspaceData -Recurse -File |
        Where-Object { $_.Name -in @('nexus.sqlite', 'launcher-key.dpapi') })
    if (@($userFiles | Where-Object Name -eq 'nexus.sqlite').Count -lt 2 -or
        @($userFiles | Where-Object Name -eq 'launcher-key.dpapi').Count -lt 2) {
        throw 'The launcher did not persist both workspaces and their credentials'
    }
    $projectFile = Join-Path $project 'installer-verification.txt'
    $vaultNote = Join-Path $vault 'installer-verification.md'
    Set-Content -LiteralPath $projectFile -Value 'Preserve project files.'
    Set-Content -LiteralPath $vaultNote -Value 'Preserve the selected Obsidian vault.'
    $userFiles += Get-Item -LiteralPath @($profile, $projectFile, $vaultNote, $note)
    $hashes = @{}
    foreach ($file in $userFiles) {
        $hashes[$file.FullName] = (Get-FileHash -LiteralPath $file.FullName).Hash
    }
    Run-Checked $setup "$installArgs /MERGETASKS=!desktopicon /LOG=`"$LogDirectory/upgrade.log`""
    if (Test-Path $desktopLink) { throw 'Upgrade left the disabled desktop shortcut' }
    Assert-Shortcut $menuLink
    Assert-Shortcut $mockLink '--mock'
    if (@(Get-ChildItem $menu -Filter '*.lnk').Count -ne 2) {
        throw 'Upgrade created duplicate Start menu shortcuts'
    }
    Run-Checked $setup "$installArgs /LOG=`"$LogDirectory/preferences.log`""
    if (Test-Path $desktopLink) { throw 'Setup forgot the saved desktop shortcut preference' }
    Run-Checked $setup "$installArgs /MERGETASKS=desktopicon /LOG=`"$LogDirectory/reenabled.log`""
    Assert-Shortcut $desktopLink
    foreach ($path in $hashes.Keys) {
        if ((Get-FileHash -LiteralPath $path).Hash -ne $hashes[$path]) {
            throw "Reinstall changed workspace state: $path"
        }
    }
    # Force installation to abort after replacing the root help file.
    $helpFile = Join-Path $program 'START-HERE.txt'
    $rollbackMarker = 'Keep the previous program files when an upgrade fails.'
    Set-Content -LiteralPath $helpFile -Value $rollbackMarker
    $runtimeDll = Join-Path $program 'runtime/python313.dll'
    Move-Item -LiteralPath $runtimeDll -Destination "$runtimeDll.original"
    try {
        New-Item -ItemType Directory -Path $runtimeDll | Out-Null
        Run-Checked $setup "$installArgs /LOG=`"$LogDirectory/rollback.log`"" -ExpectFailure
    } finally {
        if (Test-Path -LiteralPath $runtimeDll -PathType Container) {
            Remove-Item -LiteralPath $runtimeDll
        }
        Move-Item -LiteralPath "$runtimeDll.original" -Destination $runtimeDll -Force
    }
    if ((Get-Content -LiteralPath $helpFile -Raw).Trim() -ne $rollbackMarker -or
        -not (Select-String -LiteralPath "$LogDirectory/rollback.log" -SimpleMatch 'Rolling back changes.')) {
        throw 'The failed upgrade did not restore the previous program files'
    }
    Assert-Shortcut $desktopLink
    Assert-Shortcut $menuLink
    Run-Checked $app '--check'
    if ($Portable) {
        $extract = Join-Path $root 'Portable'
        Expand-Archive -LiteralPath $Portable -DestinationPath $extract
        Run-Checked (Join-Path $extract 'DRZ Collective\AeStudio.exe') '--check'
    }
    foreach ($path in $hashes.Keys) {
        $hashes[$path] = (Get-FileHash -LiteralPath $path).Hash
    }
    $uninstaller = (Get-ItemProperty -LiteralPath $appKey).UninstallString.Trim('"')
    $runningApp = [Threading.Mutex]::new($false, 'DRZCollectiveRunning')
    try {
        Run-Checked $uninstaller "$uninstallArgs /LOG=`"$LogDirectory/busy-uninstall.log`"" -ExpectFailure
        Assert-Shortcut $desktopLink
        Assert-Shortcut $menuLink
        if (-not (Test-Path $app) -or -not (Test-Path $appKey)) {
            throw 'Uninstall modified an installation while the app was running'
        }
    } finally {
        $runningApp.Dispose()
    }
    Run-Checked $uninstaller "$uninstallArgs /LOG=`"$LogDirectory/uninstall.log`""
    for ($attempt=0; $attempt -lt 50 -and (Test-Path $app); $attempt++) { Start-Sleep -Milliseconds 100 }
    foreach ($path in @($desktopLink, $menuLink, $mockLink, $appKey)) {
        if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
    }
    if ((Test-Path $app) -or -not (Test-Path -LiteralPath $note) -or
        (Get-Content -LiteralPath $note -Raw).Trim() -ne 'Preserve workspace data on uninstall.') {
        throw 'Uninstall did not remove the app or preserve the vault'
    }
    foreach ($path in $hashes.Keys) {
        if ((Get-FileHash -LiteralPath $path).Hash -ne $hashes[$path]) {
            throw "Uninstall changed workspace state: $path"
        }
    }
} finally {
    if (Test-Path -LiteralPath $appKey) {
        $cleanup = (Get-ItemProperty -LiteralPath $appKey).UninstallString.Trim('"')
        if (Test-Path -LiteralPath $cleanup) {
            try { Run-Checked $cleanup "$uninstallArgs /LOG=`"$LogDirectory/cleanup.log`"" }
            catch { Write-Warning "Cleanup failed: $_" }
        }
    }
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item Env:AE_LAUNCHER_DATA -ErrorAction SilentlyContinue
}
