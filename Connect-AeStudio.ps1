# Local Windows connection wizard. Does not collect account credentials.
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$root=$PSScriptRoot
$paths=@{claude='';codex=''}
function Find-Native([string]$name) {
  $cmd=Get-Command "$name.exe" -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($cmd) { return $cmd.Source }
  $candidates=@("$env:USERPROFILE\.local\bin\$name.exe","$env:LOCALAPPDATA\Programs\$name\$name.exe")
  foreach($p in $candidates){if(Test-Path -LiteralPath $p -PathType Leaf){return $p}}
  return ''
}
function Open-Link([string]$url){Start-Process $url}
function Show-Error([string]$s){[void][Windows.Forms.MessageBox]::Show($s,'DRZ Collective')}
function Open-Terminal([string]$file,[string]$arguments){
  # Use the official executable directly; no credential capture or shell interpolation.
  Start-Process -FilePath $file -ArgumentList $arguments -WorkingDirectory $root -Wait -PassThru
}
$form=New-Object Windows.Forms.Form
$form.Text='DRZ Collective | Connect agents';$form.ClientSize=New-Object Drawing.Size(620,350);$form.StartPosition='CenterScreen';$form.FormBorderStyle='FixedDialog';$form.MaximizeBox=$false
$form.BackColor=[Drawing.Color]::FromArgb(24,24,26);$form.ForeColor=[Drawing.Color]::White;$form.Font=New-Object Drawing.Font('Segoe UI',10)
function Label([string]$text,[int]$x,[int]$y,[int]$w,[int]$h){$l=New-Object Windows.Forms.Label;$l.Text=$text;$l.SetBounds($x,$y,$w,$h);$form.Controls.Add($l);return $l}
function Button([string]$text,[int]$x,[int]$y,[int]$w,[int]$h){$b=New-Object Windows.Forms.Button;$b.Text=$text;$b.SetBounds($x,$y,$w,$h);$b.FlatStyle='Flat';$b.BackColor=[Drawing.Color]::FromArgb(48,48,51);$b.ForeColor=[Drawing.Color]::White;$form.Controls.Add($b);return $b}
$heading=Label 'Connect your AI team' 20 16 570 35;$heading.Font=New-Object Drawing.Font('Segoe UI',19,[Drawing.FontStyle]::Bold)
$null=Label 'Sign in using the official tools. No passwords are entered here.' 22 57 575 28
$labels=@{}
function Refresh-Tools {
  foreach($n in @('claude','codex')){
    if(-not $paths[$n] -or -not (Test-Path -LiteralPath $paths[$n] -PathType Leaf)){$paths[$n]=Find-Native $n}
    $labels[$n].Text=if($paths[$n]){'CLI found - sign in or check status'}else{'CLI not found - install or browse'}
  }
}
function Choose-Exe([string]$n){$d=New-Object Windows.Forms.OpenFileDialog;$d.Filter="$n executable|$n.exe";$d.CheckFileExists=$true;try{if($d.ShowDialog() -eq 'OK'){if([IO.Path]::GetFileName($d.FileName) -ine "$n.exe"){throw 'Select the official native executable.'};$paths[$n]=$d.FileName;Refresh-Tools}}finally{$d.Dispose()}}
function Login-Agent([string]$n){try{if(-not $paths[$n]){throw 'Install the official CLI or select its executable first.'};$args=if($n -eq 'claude'){'auth login'}else{'login'};$p=Open-Terminal $paths[$n] $args;if($p.ExitCode -eq 0){$labels[$n].Text='Sign-in command completed - check status'}else{$labels[$n].Text="Sign-in exited ($($p.ExitCode))"}}catch{Show-Error $_.Exception.Message}}
function Status-Agent([string]$n){try{if(-not $paths[$n]){throw 'CLI not found.'};$args=if($n -eq 'claude'){@('auth','status')}else{@('login','status')};$result=& $paths[$n] @args 2>&1;$code=$LASTEXITCODE;$labels[$n].Text=if($code -eq 0){'CLI reports authentication available'}else{'Authentication not confirmed'};Show-Error (($result | Out-String).Trim())}catch{Show-Error $_.Exception.Message}}
foreach($n in @('claude','codex')){
 $y=if($n -eq 'claude'){100}else{175};$name=if($n -eq 'claude'){'Claude Code'}else{'Codex'}
 $null=Label $name 22 $y 190 25
 $labels[$n]=Label '' 22 ($y+27) 265 32
 $install=Button 'Install' 300 $y 70 30;$browse=Button 'Browse' 375 $y 70 30;$login=Button 'Sign in' 450 $y 70 30;$status=Button 'Check' 525 $y 70 30
 $install.Tag=$n;$browse.Tag=$n;$login.Tag=$n;$status.Tag=$n
 $install.Add_Click({param($sender,$e) if($sender.Tag -eq 'claude'){Open-Link 'https://code.claude.com/docs/en/setup'}else{Open-Link 'https://github.com/openai/codex'}})
 $browse.Add_Click({param($sender,$e) try{Choose-Exe $sender.Tag}catch{Show-Error $_.Exception.Message}})
 $login.Add_Click({param($sender,$e) Login-Agent $sender.Tag})
 $status.Add_Click({param($sender,$e) Status-Agent $sender.Tag})
}
$null=Label 'Existing build required. Live mode uses provider quotas. Current CLI tasks are advisory only.' 22 246 575 38
$refresh=Button 'Refresh' 22 300 85 34;$refresh.Add_Click({Refresh-Tools})
$build=Button 'Build app' 114 300 100 34;$build.Add_Click({try{Start-Process powershell.exe -ArgumentList ('-NoProfile -NoExit -File "'+(Join-Path $root 'Install-AeStudio.ps1')+'"')}catch{Show-Error $_.Exception.Message}})
$mock=Button 'Open demo' 325 300 120 34
$launch=Button 'Open DRZ Collective' 452 300 143 34
$script:mode=''
$mock.Add_Click({$script:mode='Mock';$form.Close()})
$launch.Add_Click({if(-not $paths.claude -or -not $paths.codex){Show-Error 'Find both official CLI executables first, or use Open demo.';return};$script:mode='Live';$form.Close()})
Refresh-Tools
[void]$form.ShowDialog();$form.Dispose()
if($script:mode){
 if($script:mode -eq 'Live'){$env:NEXUS_ENABLE_CLI='1';$env:NEXUS_CLAUDE_EXE=$paths.claude;$env:NEXUS_CODEX_EXE=$paths.codex}
 try{if($script:mode -eq 'Live'){& (Join-Path $root 'Launch-AeStudio.ps1') -Live}else{& (Join-Path $root 'Launch-AeStudio.ps1') -Mock}}catch{Show-Error $_.Exception.Message;throw}
}
