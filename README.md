# Ae Studio v0.5 source package

Start with [QUICKSTART.md](QUICKSTART.md) and [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md). The following is the inherited v0.4 backend reference; v0.5 extends it with a native desktop and owner-operated integrations. Older limitations may be partially addressed in v0.5; see the ledger for the current status.

# Ae Studio — backend v0.4 development source

This is an extension of NEXUS Backend v0.3, retaining the existing package/binary name (`nexus-backend`) and NEXUS_* environment variables for compatibility. It is not a finished executable or an autonomous game studio. Build and run the included mock tests before using a real project. The owner-operated Python integration helpers are separate processes; no Electron, local LLM, or cloud hosting required.

## Windows setup

1. Extract to a private local folder. Install stable Rust and Visual Studio C++ Build Tools if needed; Python 3.10+ is needed for optional MCP helpers and smoke tests.
2. In PowerShell in the extracted folder, set `$env:NEXUS_DATA` to an absolute private folder (one per project), `$env:NEXUS_PROJECT` to a **disposable copy** of the local project, `$env:NEXUS_VAULT` to an authorized project-specific Obsidian folder. Default project is `data/workspace` and default vault is bundled `knowledge/vault`. For an external vault copy the relevant starter knowledge notes into it yourself; do not copy over your existing notes. Avoid sharing an entire private vault with a cloud provider.
3. Run `cargo test --locked` then `.\setup.ps1 -Mock` to build and create a local API key. Save the key privately. Run `.\start.ps1 -Mock` to start a test backend. In a second terminal set `$env:AE_LOCAL_API_KEY` to the generated local key. `Invoke-RestMethod http://127.0.0.1:47831/health` should succeed. Every `/v1` route requires `Authorization: Bearer <local key>`.
4. Before using live providers, configure Claude Code and Codex via official CLI sign-in; the current adapter is deliberately read-only/advisory. Native executable paths can be set via `NEXUS_CLAUDE_EXE` and `NEXUS_CODEX_EXE`. Set `NEXUS_ENABLE_CLI=1` only when you trust the installed tools. Set `GEMINI_API_KEY` and `NEXUS_GEMINI_MODEL` for Gemini. Use only approved project content. Check actual CLI versions/permissions on Windows.
5. For Groq, run `.\set-groq-key.ps1` and enter a **replacement** key (the earlier key shared in chat should be revoked). `.\start.ps1 -Groq` decrypts via Windows DPAPI after you confirm free tier. For FreeLLMAPI, install the gateway separately, configure free-only routes and your gateway key using the example config, then `.\start.ps1`. No paid automatic fallback in this backend; actual billing tier is not remotely verified. Never commit real keys.

## HTTP API

All POST bodies JSON. Local backend listens on loopback only. The bearer is an owner credential, not a per-agent capability. Keep it private.

| Method | Route | Purpose |
| --- | --- | --- |
| GET | /health | Version and status |
| GET | /v1/agents, /v1/providers | Roster and provider configuration (not connection proof) |
| GET/POST | /v1/tasks | List and queue task `{agent,prompt,skills}` |
| GET | /v1/tasks/{id} | Task result and status |
| POST | /v1/tasks/{id}/decision | `{decision:"approved"/"rejected"/"deferred"}` on tester report |
| POST | /v1/tasks/{id}/followup | `{agent,prompt,skills}`; explicit approved tester report -> lead proposal task |
| POST | /v1/tasks/{id}/cancel | `{}`; queued only |
| GET/POST | /v1/workflows | List or create `{title,steps:[{agent,prompt,skills,depends_on,resources}]}`; indices zero-based and earlier only |
| POST | /v1/queue/pause | `{paused:true}`; stops new work only |
| GET | /v1/resources, /v1/usage | Available RAM; attempted requests by provider, not token consumption |
| POST | /v1/memory/search | `{query}` searches bounded markdown files |
| GET | /v1/memory/events | Retrieval/handoff activity |
| GET/POST | /v1/skills | List or install shared prompt skill `{id,markdown}` |
| GET/POST | /v1/proposals | List or propose `{task_id,path,base_hash,content}` for completed lead task |
| POST | /v1/proposals/{id}/apply | `{}`; owner approves exact text replacement |
| POST | /v1/proposals/{id}/rollback | `{}`; only if file still matches expected state |
| POST | /v1/sfx | `{kind:"slash",duration:1.2,seed:42}`; offline mono WAV |

Example:
```powershell
$h=@{Authorization="Bearer $env:AE_LOCAL_API_KEY"}
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:47831/v1/workflows -Headers $h -ContentType 'application/json' -InFile .\templates\weapon-workflow.json
Invoke-RestMethod http://127.0.0.1:47831/v1/memory/events -Headers $h
```

## What the core enforces
- One worker, persistent queue and declared step dependencies. Failed/cancelled prerequisites block descendants. A task owns its assigned resource labels; external CLI/Studio edits are **not** locked by this database. No multi-agent write execution enabled. Interrupted tasks are failed at restart rather than silently replayed.
- Available RAM under 512 MiB pauses new jobs. Does not terminate active programs or monitor GPU memory. Not benchmarked.
- Retrieval and handoff persistence required around execution. Generated handoff notes are stored under `Ae Studio/<project hash>/Handoffs`; previous same-project handoffs can be retrieved. Project identity is pinned to the database; use separate project-specific vault scopes. Model results are unverified, mock results are labeled, and selected known key patterns are redacted (not a comprehensive DLP guarantee). No automatic rewriting of user notes.
- File proposals are owner-submitted and applied only on explicit request. Existing content stored before replacement and rollback rejects later changes. Supports small local text files only, not .blend/.rbxl or external tools. Do not concurrently edit files outside Ae during application or rollback. No automatic conversion of model output to proposals; UI/client must present and submit them. No autonomous publishing.
- Shared skills are prompt files, not automatic install of executable provider plugins. Seeded knowledge is documentation and reference links, not model training.

## Optional Studio integrations
### MCP (owner-operated, not wired into the Rust agent loop)
Enable Roblox Studio MCP in Assistant settings. Copy `config/mcp.example.json` to a private `config/mcp.json` and verify the command. Only trusted servers/commands may be configured. List tools using `python tools/mcp_bridge.py config/mcp.json Roblox_Studio list`. For a call, save JSON `{ "tool":"list_roblox_studios", "arguments":{} }` and run `python tools/mcp_bridge.py config/mcp.json Roblox_Studio call --input call.json --approve`. Tool schemas are discovered from the real server. Select the explicit Studio ID from the returned list; never guess. For sequences, use `scenario` with a JSON array of call objects and `--output evidence.json --approve`. Include explicit stop-play action at the end; if the sequence errors, stop play manually. Use a test copy. For mobile, set Studio device simulation yourself and run a separate evidence session. The bridge does not simulate native touch gestures or implement an agent-controlled loop. ForgeGUI can be registered by the owner if a compatible stdio server is available; HTTP transport and automatic publishing are not implemented. Use the same config as a reference, not automatic changes to CLI config.

`python tools/queue_playtest.py evidence.json --device pc` queues the three PC profiles against text evidence. Repeat for mobile with separately captured evidence and `--device mobile`. Text-only reviewer route does not see screenshots. AI age perspectives are hypothetical, not real human research. Tester suggestions stay pending until you approve; use followup to queue a developer task. Evidence may contain private project information; inspect before submitting.

### Blender
`powershell -File tools/blender.ps1 -Scene C:\path\model.blend -Mode glb -Output C:\path\preview.glb` starts installed Blender headlessly, exports animations and geometry, and exits. `inspect` produces JSON, `fbx` exports FBX with baked animation. Set `AE_BLENDER_EXE` if detection fails. No live viewport, model creation bridge, or Roblox publishing yet. Only use trusted scenes.

### Effects
`/v1/sfx` produces deterministic procedural WAV audio (impact/slash/laser/UI/rumble). `templates/CustomAura.luau` is an untested Roblox particle/light example. No audio upload, visual editor or custom texture/mesh effects generator integrated yet.

## Verification
`python tests/test_mcp.py` runs a simulated stdio server test; `python tests/workflow_sql.py` tests the actual dependency query and migration against SQLite. See [DEVELOPMENT-PROGRESS.md](DEVELOPMENT-PROGRESS.md) for current verification, known gaps, and the next milestone.

References: https://create.roblox.com/docs/studio/mcp ; https://create.roblox.com/docs/studio/device-simulator ; https://docs.blender.org/manual/en/3.0/advanced/command_line/arguments.html ; https://modelcontextprotocol.io/specification/2025-06-18/basic/transports
