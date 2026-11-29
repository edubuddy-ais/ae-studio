# Ae Studio v0.5 quick start (Windows)

Open AeStudio and use **Home** to send a prompt to the Project Director. Connect your models in **Settings**. In a launcher session, **Projects → Open another project** selects an existing Roblox project and Obsidian vault for the next launch. **Company** shows employee activity and **My Team** explains their responsibilities. Open **Settings → Advanced workflow tools** for manual assignments and file approvals.

Use a disposable workspace to verify integrations. Local file compilation, model reviews and actual Studio gameplay tests have different evidence. A model connection requires a working inference request in addition to account sign-in.

## 1. Build and test

Install stable Rust (rustup.rs), Microsoft Visual Studio C++ Build Tools (Desktop development with C++), and Python 3.10+. Extract to a private folder. Open PowerShell there:

```powershell
.\Install-AeStudio.ps1
.\Launch-AeStudio.ps1 -Mock
```

If PowerShell blocks a locally downloaded script, inspect its source first, then use the normal per-file Unblock-File mechanism if you trust it. Do not disable system-wide execution policy. The build script stops on any failing test. If it fails, save the error and fix it before using live projects. The launcher opens one local Rust backend and one native UI; no separate browser tabs or cloud hosting are needed. Mock data is isolated by default. On launch, review the local API status. In Workflow, use Resume queue if it is paused from an earlier run.

## 2. Connect real accounts

Close mock mode first. Use a **separate disposable local project and project-scoped Obsidian vault**. Edit a private copy of `config/live.example.ps1` and dot-source it in PowerShell 7; no secrets go in the vault or repository. If you use an existing vault, copy in only the starter notes you want to share. Claude and Codex require supported official CLI installations/sign-in, and are deliberately limited to advisory/read-only tasks. Gemini requires a provider key and actual model name.

In a live session, open Settings and choose **List models** to check a Gemini, Groq, or local FreeLLMAPI key. Paste the key for one-time discovery. For a key already configured in the launcher, select the provider and leave the field empty. Use the returned model ID in your private provider configuration. Discovery does not send prompts or verify billing tier.

For the six reviewers, choose FreeLLMAPI or Groq. Install and configure your FreeLLMAPI gateway separately, select free-only routes and an available vision model/profile, and confirm no paid billing. Or revoke the Groq key previously pasted into chat, run `set-groq-key.ps1` with a replacement, set `AE_GROQ_VISION_MODEL` to a model you verified supports images, then launch:

```powershell
.\Launch-AeStudio.ps1 -Live -Groq
```

For FreeLLMAPI, launch `-Live` without `-Groq`. A free-tier claim is not a billing guarantee; this software never selects a separate paid fallback but cannot inspect your upstream billing account. Request budget defaults to 20 attempts/day across local tasks and external tester calls. Model calls can still use provider quotas. Provider configuration on Settings is not a live connection test.

## 3. Core workflow

Overview/Agents queues a task for a chosen agent and optional shared skill IDs. Workflow can ask a lead for a JSON plan; inspect the response, edit it if needed and queue reviewed JSON. Dependencies use zero-based earlier-step indexes. One active worker prevents overlapping backend jobs. Each task retrieves project memory and saves a handoff. Read-only suggestions are not applied automatically. For code edits, read the file in Studio to get a hash, stage the exact replacement against a completed lead task, then explicitly approve in Workflow. Rollback refuses later changes. Avoid editing that same file from other apps during an apply. Do not put account secrets in prompts or project files shared with providers.

## 4. Roblox / ForgeGUI / playtests

Enable Roblox Studio MCP in Studio. Use a disposable place, copy `config/mcp.example.json` to `config/mcp.json`, and update the command and permissions for your installed server. Discover actual tool schemas from Studio page before preparing any call file. Only configure trusted MCP servers. ForgeGUI may be configured as a compatible stdio server; its actual connector has not been validated. UI's MCP action executes only an owner-supplied allowlisted JSON call; an agent cannot pick arbitrary commands or arguments.

Copy `config/playtest.example.json` separately for PC and mobile. Supply real `start`, `stop`, `capture`, `console` and input action arguments from discovered schemas. Do not use placeholder arguments. Confirm test copy, screenshot sharing, and correct device mode. Set mobile Device Simulator manually before the mobile run. Pause the lead queue, wait until there is no active task and refresh. Playtesting page runs three selected age profiles sequentially with a separate session each. Every model decision is limited to named input actions, and screenshots/logs are saved under the project's data directory. If screenshot or vision is unavailable, testing fails instead of inventing observations. Reports are recorded in Obsidian, and suggestions require owner approval. Approval alone does not change the game; explicitly queue a follow-up developer task. Use emergency stop and stop Studio manually if cleanup fails. Do not treat simulated personas as evidence of actual children's preferences or physical touchscreen behavior.

For a scripted regression, add a `regression` object to the profile. Supply an ordered `sequence` of approved action IDs, an `expect_console` array with at least one marker printed by your test place, and an optional `reject_console` array. Ae Studio compares samples with the pre-play console and records which markers appeared. It runs one session, saves evidence locally and sends zero inference requests. Use unique test markers that will be observable within the returned console output.

Use the official Roblox Studio MCP server, `Roblox_Studio`, for Studio inspection, editing and playtesting. No third-party Studio bridge is required. Use the installed Blender executable directly for modeling, rigging and animation. Ae Studio checks the discovered tool names, required arguments, types and enum values before starting play.

For current Roblox Studio builds, use `list_roblox_studios` to identify the **specific disposable window**. Set `project` and `studio_id` in each profile. Set `state.path` to the keys leading to the play-state value returned by `get_studio_state`, and copy the observed `state.edit` and `state.play` values into the profile. The helper injects the Studio ID into every scoped call and rechecks the target schema. Older servers that expose `set_active_studio` can use the legacy `select` call instead. On a disconnection during cleanup, the current-protocol helper can reconnect once to restore Edit mode. It never replays Start or player input.

For Company inspection, add `companyInspection` under the Studio server in your private MCP configuration. Supply the active project directory, the Studio ID, and up to three schema-valid `reads` for `search_game_tree`, `inspect_instance`, `script_read` or `get_console_output`. In Home, select **Inspect Studio** when submitting the CEO prompt. Studio read results can enter the Company's model context. Approve only reads you want the Company to use.

To schedule a scripted test with that mission, set `AE_COMPANY_PC_REGRESSION` or `AE_COMPANY_MOBILE_REGRESSION` to an absolute profile path before launching DRZ Collective. The profile must use an explicit Studio ID, confirm the disposable project and device, and include a `regression` section. The approved Company plan schedules those existing tester roles after their delivery dependencies. It runs one test at a time and stores screenshots and fresh console assertions in the project data directory. Profile or MCP configuration changes require a new mission snapshot. A scripted test checks the scene open in Studio at execution time. Its result does not prove that an advisory deliverable was applied. Capture call latency is diagnostic timing and does not measure in-game FPS. Set the mobile emulator in Studio before the mobile test.

For reversible owner-approved Studio edits, add `companyEdits` with `project`, `studio_id`, `confirmed_test_copy: true` and a list of exact `paths`. Add `execute_luau` to that server's allowlist. Use the existing **Studio → MCP call** action with an owner-reviewed JSON file. Supported changes include selected scalar Lighting and BasePart properties and empty folders created by DRZ Collective. For example:

```json
{"studio_edit":{"kind":"property","path":"game.Lighting","class":"Lighting","property":"Brightness","value":2}}
```

The tool writes a receipt under `studio-edits` before changing Studio, then reads the value back in a separate call. Use `{"studio_rollback":"<receipt ID>"}` through the same action to restore the previous value or remove the still-empty managed folder. Rollback refuses intervening changes. An unconfirmed write requires inspecting the open place before retrying. These files give owners an exact approval path for bounded edits. They do not authorize model-produced Luau, arbitrary object deletion, or publishing.

`AE_COMPANY_QA_RETRIES` sets the Company advisory correction budget from 0 to 3, with a default of 1. It applies to proposal findings. A failed Studio console assertion with confirmed Play and Edit states can queue one triage task when the budget is nonzero. It goes to Codex when the CEO attached an exact script for repair, or to QA for diagnosis. Neither a failed assertion nor a model proposal authorizes a write.

## 5. Blender and effects

Studio > Blender: enter a trusted existing `.blend` path and click `preview` then `Load generated snapshot`. Use orbit to inspect up to 3,000 material-color triangles. Snapshot is sampled, not continuously updated or textured. `inspect`, `fbx`, `glb` write unique files to data/exports. `generate` takes a declarative JSON spec, e.g. `templates/model.example.json`, and creates a real .blend scene with primitives/materials/object keyframes. This is not full rigging or a substitute for Blender's editor. Ae launches your installed Blender headlessly; set `AE_BLENDER_EXE` if auto-detection fails. Pause queue before external jobs. SFX generates WAV locally. VFX generates RGBA textures locally; adapt the provided Luau aura template and inspect it inside Roblox Studio.

## 6. Uploads

Use a scoped Roblox Open Cloud Assets API key (`ROBLOX_API_KEY`). Copy `config/upload.example.json`, set actual file, type, owner, exact SHA-256 (PowerShell `Get-FileHash -Algorithm SHA256`) and confirmations. Upload from Studio page only after checking the asset and creator. Uploads are permanent and can be moderated. Model upload does not itself bind animation IDs; upload Studio-authored animation `.rbxm`/`.rbxmx` separately and wire in Studio. The tool returns operation status and local receipt, not a guarantee of usable or approved assets. Do not automatically retry uncertain uploads.

## 7. Laptop settings

Single worker, one external tool job from UI, capped screenshot steps, on-demand Blender, no local LLM or Chromium. Mascots animate only when the Agents page is visible and a lead is running. Backend pauses new work when available RAM is below 512 MiB. This is a gate, not full memory/GPU control; close heavy software if memory gets tight. No performance claims until measured on your RTX 3050 / 8 GB laptop.

See `IMPLEMENTATION_STATUS.md` for exact limitations, and `README.md` for inherited v0.4 API details. `AGENTS.md` provides the next implementation/verification requirements.

Official reference links: https://create.roblox.com/docs/studio/mcp ; https://create.roblox.com/docs/studio/testing-modes ; https://create.roblox.com/docs/cloud/guides/usage-assets ; https://console.groq.com/docs/vision ; https://docs.rs/eframe/0.31.1/eframe/ ; https://docs.blender.org/manual/en/latest/advanced/command_line/arguments.html

### Run a standalone Luau regression with company chat

Attach one short Luau module and one project file ending in `.regression.json`, then enable **Propose an edit to one attached Luau script**. Use a suite that fits in the complete attachment excerpt (900 characters). For example, this tests the module table's `abilities` function:

```json
{"cases":[{"name":"five-abilities","function":"abilities","args":[],"expected":5}]}
```

Use up to twelve cases with scalar arguments and returns. The suite is snapshotted with the conversation. The Company execution log shows local runtime results separately from syntax and gameplay evidence. The delivery loop can request one correction, and separately approving a file write reruns the same suite against the proposed bytes. These tests exercise pure Luau modules without Roblox services.

For a generated GLB, select it under **Assets → Generated by your team** and use **Create model snapshot** with the agent queue paused. **Load snapshot** in Blender tools opens the sampled material-color orbit view.
