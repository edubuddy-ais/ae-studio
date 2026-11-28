# PowerShell 7+. Configure only free-tier accounts/models in the local FreeLLMAPI gateway first.
$env:FREELLMAPI_API_KEY = Read-Host 'FreeLLMAPI unified API key' -MaskInput
$env:NEXUS_FREELLMAPI_PORT = '31415' # Desktop gateway; change to 3001 for default server install.
$env:NEXUS_FREELLMAPI_MODEL = 'auto' # Or a free-only routing profile, e.g. auto:reviewers.
$confirm = Read-Host 'Have you disabled paid routes and verified free-tier upstream accounts? Type YES'
$env:NEXUS_FREELLMAPI_FREE_ONLY_CONFIRMED = if ($confirm -ceq 'YES') { '1' } else { '0' }
$env:GEMINI_API_KEY = Read-Host 'Gemini lead API key' -MaskInput
$env:NEXUS_GEMINI_MODEL = Read-Host 'Gemini model ID (confirm free tier in AI Studio)'
$env:NEXUS_DAILY_REQUESTS = '20'
# Optional CLI usage: first install and authenticate the official CLI executables.
# $env:NEXUS_ENABLE_CLI = '1'
# $env:NEXUS_CLAUDE_EXE = 'C:\path\to\claude.exe'
# $env:NEXUS_CODEX_EXE = 'C:\path\to\codex.exe'
# $env:NEXUS_VAULT = 'C:\path\to\dedicated-NEXUS-vault'
# $env:NEXUS_PROJECT = 'C:\path\to\project'
