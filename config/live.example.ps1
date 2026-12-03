# Dot-source in a private PowerShell 7+ session before Launch-AeStudio.ps1 -Live.
# Select a separate, disposable project and a dedicated project-specific vault.
# $env:NEXUS_DATA='C:\AeStudio\MyProjectData'
# $env:NEXUS_PROJECT='C:\AeStudio\DisposableProjectCopy'
# $env:NEXUS_VAULT='C:\AeStudio\MyProjectVault'
# Use Settings to connect official Claude Code and Codex accounts. Optional path overrides follow.
# $env:NEXUS_ENABLE_CLI='1'
# $env:NEXUS_CLAUDE_EXE='C:\path\claude.exe'
# $env:NEXUS_CODEX_EXE='C:\path\codex.exe'
# $env:GEMINI_API_KEY=Read-Host 'Gemini key' -MaskInput
# $env:NEXUS_GEMINI_MODEL=Read-Host 'Gemini model ID'
# $env:FREELLMAPI_API_KEY=Read-Host 'FreeLLMAPI key' -MaskInput
# $env:NEXUS_FREELLMAPI_PORT='31415'
# $env:NEXUS_FREELLMAPI_MODEL='auto'
# $env:AE_FREELLMAPI_VISION_MODEL=Read-Host 'Verified free vision routing profile'
# Set this ONLY after verifying all gateway upstream routes are free:
# $env:NEXUS_FREELLMAPI_FREE_ONLY_CONFIRMED='1'
# Optional Roblox Open Cloud scoped assets key:
# $env:ROBLOX_API_KEY=Read-Host 'Roblox Open Cloud key' -MaskInput
# $env:AE_BLENDER_EXE='C:\Program Files\Blender Foundation\Blender 4.5\blender.exe'
# $env:NEXUS_DAILY_REQUESTS='20'
