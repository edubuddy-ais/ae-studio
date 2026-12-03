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

Open a live workspace and select **Sign in with Claude** or **Sign in with ChatGPT** during first launch or in **Settings → Connected accounts**. DRZ checks the installed CLI and rediscovers existing account sessions on launch. Expand the installation row to see the executable path and version. If your CLI uses a nonstandard location, launch with `NEXUS_CLAUDE_EXE` or `NEXUS_CODEX_EXE` set to the exact executable.

On Windows, approve installation to open the official WinGet window for Claude Code or the official npm package for Codex. If npm is missing, DRZ offers the official Node.js LTS package through WinGet when available. Install Node.js first, then approve the Codex install separately. The installer window shows its actual progress. The app refreshes discovery when it exits. Use **Official setup** if the package manager is unavailable.

Complete authentication in the system browser. Follow the official CLI window if Claude asks you to enter an authorization code there. Supported Codex versions offer **Use device code**. DRZ never needs a Claude or OpenAI API key for these buttons. **Switch account** signs out via the CLI first. **Sign out** also signs out that CLI session outside DRZ Collective.

**Signed in** means the CLI verified the account. **Connected** means inference succeeded in this run. Approve **Test connection** to spend one small inference attempt, or let an ordinary employee task verify the route. Account sessions are reused across launches. Choose CLI defaults in **Settings → Advanced models and operating limits** and optional per-specialist model IDs in **My Team**. Model access depends on the signed-in account.

Use a separate disposable project and a project-scoped Obsidian vault for live integrations. Claude and Codex use the existing read-only agent runner. Gemini and optional reviewer APIs use their own separately configured connections.

In a live session, open Settings and choose **List models** to check a Gemini, OpenRouter, or local FreeLLMAPI key. Paste the key for one-time discovery. For a key already configured in the launcher, select the provider and leave the field empty. Use the returned model ID in your private provider configuration. Discovery does not send prompts or verify billing tier.

For the six reviewers, connect a free vision-capable OpenRouter model or a loopback FreeLLMAPI gateway in Settings. Confirm the upstream model and billing settings before enabling the route. Shared request budgets count local attempts, including failed requests. The default limit is 20 per day.

## 3. Core workflow

Submit the feature request on **Home**. Company uses the existing project inventory, selected Studio binding, approved references and vault context. With Automatic routing, the director can use an existing reviewer or a signed-in Claude/Codex account with budget available. A pinned route remains explicit.

For a new gameplay feature in a Rojo project, Company looks for one project-relative server directory in the `ServerScriptService` tree of `default.project.json`. The plan records the prospective `.server.luau` path. Review the plan, delivery and exact file change. Applying the file checks the mapping and the destination again. A valid new source file still needs synchronization to Studio and gameplay evidence. Other layouts can use an explicitly attached script. Use **Projects → Open development tools → Game health inspector** to check local sources and prepare a Director review.

Overview/Agents queues a task for a chosen agent and optional shared skill IDs. Workflow can ask a lead for a JSON plan; inspect the response, edit it if needed and queue reviewed JSON. Dependencies use zero-based earlier-step indexes. One active worker prevents overlapping backend jobs. Each task retrieves project memory and saves a handoff. Read-only suggestions are not applied automatically. For code edits, read the file in Studio to get a hash, stage the exact replacement against a completed lead task, then explicitly approve in Workflow. Rollback refuses later changes. Avoid editing that same file from other apps during an apply. Do not put account secrets in prompts or project files shared with providers.

## 4. Roblox / ForgeGUI / playtests

Enable MCP in Roblox Studio and open the disposable place. In Projects choose **Connect Studio → Find Studio windows**. Select the matching window by name and instance ID. DRZ uses the official Windows launcher when it is installed and no custom MCP configuration exists. This grants scoped inspection. To use advanced, owner-defined operations, copy `config/mcp.example.json` to `config/mcp.json`, and update the command and permissions for your installed server. Discover actual tool schemas from Studio page before preparing any call file. Only configure trusted MCP servers. ForgeGUI may be configured as a compatible stdio server; its actual connector has not been validated. UI's MCP action executes only an owner-supplied allowlisted JSON call; an agent cannot pick arbitrary commands or arguments.

For a place with startup self-tests, open **Playtest evidence**, select PC or Mobile, and expand **Automatic Company regression**. Confirm the disposable window and device mode. Enter the exact success marker your game emits after its gameplay assertion passes. The place must also emit `DRZ_DEVICE pc` or `DRZ_DEVICE mobile` based on its observed controls. DRZ checks for fresh output after Play starts and saves screenshots locally. The shortcut supports official Studio schemas with an unambiguous Edit/Play control and state field. Use a separate Studio window/profile per device or set the simulator to the required mode before each run.

Copy `config/playtest.example.json` separately for PC and mobile. Use discovered schemas for the approved input actions. Modern profiles can omit `start` and `stop` when the server exposes one supported, unambiguous play control. They can also omit `capture` and `console` when those tools require only the Studio ID. Supply explicit calls for other supported schemas. Confirm the test copy, screenshot sharing, and correct device mode. Set mobile Device Simulator manually before the mobile run. Pause the lead queue, wait until there is no active task and refresh. Playtesting runs profiles sequentially with a separate session each. Each model decision is limited to approved actions. Screenshots and logs are saved under the project data directory and reports are recorded in Obsidian. Use emergency stop to request cleanup. Restore Edit mode manually if the report says cleanup was unconfirmed.

For a scripted regression, add a `regression` object to the profile. Supply an ordered `sequence` of approved action IDs, an `expect_console` array with at least one marker printed by your test place, and an optional `reject_console` array. Ae Studio compares samples with the pre-play console and records which markers appeared. It runs one session, saves evidence locally and sends zero inference requests. Use unique test markers that will be observable within the returned console output.

To enforce a runtime budget, add `"measurements":{"frame_ms":{"max":25}}` inside `regression` and have the approved gameplay harness emit a measured line such as `DRZ_METRIC frame_ms=16.7`. A measurement needs at least one fresh sample, and all observed fresh samples must meet the configured bounds. The report includes the observed extrema. Use instrumentation from the test place. Capture latency measures the tool call.

Use the official Roblox Studio MCP server, `Roblox_Studio`, for Studio inspection, editing and playtesting. No third-party Studio bridge is required. Use the installed Blender executable directly for modeling, rigging and animation. Ae Studio checks the discovered tool names, required arguments, types and enum values before starting play.

For current Roblox Studio builds, use `list_roblox_studios` to identify the **specific disposable window**. Set `project` and `studio_id` in each profile. Set `state.path` to the keys leading to the play-state value returned by `get_studio_state`, and copy the observed `state.edit` and `state.play` values into the profile. The helper injects the Studio ID into every scoped call and rechecks the target schema. Older servers that expose `set_active_studio` can use the legacy `select` call instead. On a disconnection during cleanup, the current-protocol helper can reconnect once to restore Edit mode. It never replays Start or player input.

For Company inspection, add `companyInspection` under the Studio server in your private MCP configuration. Supply the active project directory, the Studio ID, and up to three schema-valid `reads` for `search_game_tree`, `inspect_instance`, `script_read` or `get_console_output`. In Home, select **Inspect Studio** when submitting the CEO prompt. Studio read results can enter the Company's model context. Approve only reads you want the Company to use.

Set `AE_COMPANY_PC_REGRESSION` and `AE_COMPANY_MOBILE_REGRESSION` to absolute profile paths before launching DRZ Collective. Each profile must use an explicit Studio ID, confirm the disposable project and device, and include a `regression` section. For an inspected advisory mission, the approved plan runs the profiles after their delivery dependencies against the scene open at execution time. For a scoped script mission, the configured profiles run sequentially after you accept the delivery and approve the actual file write. Reports record the proposal ID and source hash. Configure your existing Studio/Rojo sync and use an assertion that exercises the changed script. The on-disk hash alone cannot establish that Studio loaded that revision. Profile or MCP configuration changes require a new mission snapshot. Set the mobile emulator in Studio before the mobile test.

For reversible owner-approved Studio edits, add `companyEdits` with `project`, `studio_id`, `confirmed_test_copy: true` and a list of exact `paths`. Add `execute_luau` to that server's allowlist. Use the existing **Studio → MCP call** action with an owner-reviewed JSON file. Supported changes include selected scalar Lighting and BasePart properties and empty folders created by DRZ Collective. For example:

```json
{"studio_edit":{"kind":"property","path":"game.Lighting","class":"Lighting","property":"Brightness","value":2}}
```

The tool writes a receipt under `studio-edits` before changing Studio, then reads the value back in a separate call. Use `{"studio_rollback":"<receipt ID>"}` through the same action to restore the previous value or remove the still-empty managed folder. Rollback refuses intervening changes. An unconfirmed write requires inspecting the open place before retrying. These files give owners an exact approval path for bounded edits. They do not authorize model-produced Luau, arbitrary object deletion, or publishing.

`AE_COMPANY_QA_RETRIES` sets the Company correction budget from 0 to 3, with a default of 1. It bounds advisory proposal corrections, scoped delivery retries after local Luau failures, and post-write Studio repair rounds. A failed assertion or measurement with confirmed Play and Edit states can trigger one repair task per applied revision. Codex receives the failing evidence and the exact applied source. A locally validated replacement is staged for review. Apply the pending repair to run fresh PC and mobile checks against the next write. Missing instrumentation, insufficient evidence, a stale source, a failed local check, or an exhausted budget requires human review. A failed advisory Studio regression can queue one QA diagnosis when the budget is nonzero.

## 5. Blender and effects

Studio > Blender: enter a trusted existing `.blend` path and click `preview` then `Load generated snapshot`. Use orbit to inspect up to 3,000 material-color triangles. Snapshot is sampled, not continuously updated or textured. `inspect`, `fbx`, `glb` write unique files to data/exports. `generate` takes a declarative JSON spec, e.g. `templates/model.example.json`, and creates a real .blend scene with primitives/materials/object keyframes. This is not full rigging or a substitute for Blender's editor. Ae launches your installed Blender headlessly; set `AE_BLENDER_EXE` if auto-detection fails. Pause queue before external jobs. SFX generates WAV locally. VFX generates RGBA textures locally; adapt the provided Luau aura template and inspect it inside Roblox Studio.

## 6. Uploads

Use a scoped Roblox Open Cloud Assets API key (`ROBLOX_API_KEY`). Copy `config/upload.example.json`, set actual file, type, owner, exact SHA-256 (PowerShell `Get-FileHash -Algorithm SHA256`) and confirmations. Upload from Studio page only after checking the asset and creator. Uploads are permanent and can be moderated. Model upload does not itself bind animation IDs; upload Studio-authored animation `.rbxm`/`.rbxmx` separately and wire in Studio. The tool returns operation status and local receipt, not a guarantee of usable or approved assets. Do not automatically retry uncertain uploads.

## 7. Laptop settings

Single worker, one external tool job from UI, capped screenshot steps, on-demand Blender, no local LLM or Chromium. Mascots animate only when the Agents page is visible and a lead is running. Backend pauses new work when available RAM is below 512 MiB. This is a gate, not full memory/GPU control; close heavy software if memory gets tight. No performance claims until measured on your RTX 3050 / 8 GB laptop.

See `IMPLEMENTATION_STATUS.md` for exact limitations, and `README.md` for inherited v0.4 API details. `AGENTS.md` provides the next implementation/verification requirements.

Official reference links: https://create.roblox.com/docs/studio/mcp ; https://create.roblox.com/docs/studio/testing-modes ; https://create.roblox.com/docs/cloud/guides/usage-assets ; https://docs.rs/eframe/0.31.1/eframe/ ; https://docs.blender.org/manual/en/latest/advanced/command_line/arguments.html

### Run a standalone Luau regression with company chat

Attach one short Luau module and one project file ending in `.regression.json`, then enable **Propose an edit to one attached Luau script**. Use a suite that fits in the complete attachment excerpt (900 characters). For example, this tests the module table's `abilities` function:

```json
{"cases":[{"name":"five-abilities","function":"abilities","args":[],"expected":5}]}
```

Use up to twelve cases with scalar arguments and returns. The suite is snapshotted with the conversation. The Company execution log shows local runtime results separately from syntax and gameplay evidence. Approving a file write reruns the same suite against the proposed bytes. These tests exercise pure Luau modules without Roblox services.

For a generated GLB, select it under **Assets → Generated by your team** and use **Create model snapshot** with the agent queue paused. **Load snapshot** in Blender tools opens the sampled material-color orbit view.


### Preview a textured model

Use **Open development tools → Blender → Create snapshot**, then **Load snapshot** and drag to orbit. The snapshot supports packed images connected directly to the Principled material’s Base Color through the active UV map. The preview loads at most four 128-pixel thumbnails and 3,000 triangles. Receipt-bound GLBs support embedded PNGs up to 1024 pixels per side. External image references require packing first.

### Inspect verification evidence

After applying a script with an attached standalone regression suite, search the project vault for its file name or suite digest. DRZ checks the receipt against its recorded hash and identifies historical results when the file changes. For newly created Rojo server scripts, automatic gameplay tests also require a matching source readback from the selected Studio immediately before and after play.
