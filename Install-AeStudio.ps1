$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install stable Rust from https://rustup.rs/ and Microsoft C++ Build Tools first.' }
if (-not (Get-Command python -ErrorAction SilentlyContinue)) { throw 'Install Python 3.10+ for integration helpers.' }
cargo test --features desktop
if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed; fix before proceeding.' }
cargo build --release --features desktop --bins
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
python tests/test_mcp.py
if ($LASTEXITCODE -ne 0) { throw 'MCP fixture tests failed.' }
python tests/workflow_sql.py
if ($LASTEXITCODE -ne 0) { throw 'SQL tests failed.' }
python tests/test_extensions.py
if ($LASTEXITCODE -ne 0) { throw 'Extension fixture tests failed.' }
python tests/smoke.py target/release/nexus-backend.exe
if ($LASTEXITCODE -ne 0) { throw 'HTTP integration test failed.' }
Write-Host 'Build and local tests complete. Run .\Launch-AeStudio.ps1 -Mock for first run.'
