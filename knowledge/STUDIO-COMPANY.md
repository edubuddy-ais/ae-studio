# Ae Studio company mode — owner-directed missions

## Start from Company chat

Open **Overview → Company chat** and describe the Roblox outcome. Automatic routing selects owners and uses the existing mission queue. **Solo** sends one proposal assignment. **Economy** limits the roster and task count. **Team** runs the relevant department discussion. **Quality** adds relevant review assignments.

Team and Quality can use the configured free reviewer as Project Director. It receives a bounded project summary and returns roles, responsibilities, and prerequisite assignment IDs. The app validates that plan before queueing it and shows the reason when it uses local routing. The director does not change configured provider models or grant tool permissions.

Set `AE_COMPANY_WORKERS=2` in the backend environment to allow two independent company advisory tasks to run together. One worker remains the default. Dependencies and resource locks apply in both configurations. Lead model tasks, playtests, and external tools remain exclusive. When QA identifies a blocking issue in a delivery dependency, a director-planned mission can queue one correction proposal and one recheck within its task budget. The resulting review is advisory evidence.

Use **Agents** for recent task activity and **Settings → Advanced specialist configuration** for custom profiles. Manual task entry remains available under Workflow.

The chat saves each CEO instruction and links it to its mission revision. A follow-up starts a new revision of that conversation and supersedes any unfinished predecessor. Previous records and other missions are retained. Pause stops new assignments for that mission. Stop cancels its outstanding tasks. Approve the current plan and delivery from the chat. Optional CEO decision notes are available to later assignments in the same conversation as reference.

The initial scan records known local project files without executing them. The attachments control accepts up to four project-relative image or text paths. Text excerpts are bounded and credential-redacted. PNG and JPEG previews check the saved file fingerprint. Use **Inspect read-only Studio status** to call compatible, allowlisted status tools. A maintainer can enable that read by default with `AE_COMPANY_STUDIO_STATUS=1` and a trusted `AE_MCP_CONFIG`. The inspection records an observed, blocked or skipped outcome. Gameplay tests and asset changes use their existing controls and approvals.

Team and Quality missions allow at most two one-step specialist requests. Assistance may add an unused role within the existing task cap. The requesting agent and dependency come from the queue. Requests grant no tool permissions or public search access.

For model image analysis, select **Send attached images to the configured vision reviewer** and include the project PNG or JPEG paths. The selected vision route receives the approved bytes for one planning assignment. An unsupported model or a changed reference surfaces an error.

The default Academy folder is `Ae Studio Academy` inside the active Obsidian vault. Put exact agent IDs in filenames such as `Handbooks/creative-director.md`. The same ID filenames are also supported under `Agent Handbooks` or directly under the Academy folder. Set `AE_ACADEMY_FOLDER` to a vault-relative folder if your import uses another name. Academy and vault activity show the recorded source and revision.

The company chat labels an accepted proposal as an advisory delivery. With `AE_LUAU_COMPILE` configured, the existing File approvals action runs a syntax check before applying a company Luau proposal. The execution log displays the result. Gameplay testing remains a separate operation.

## Run a mission from the desktop

Open **Workflow → Company**. Enter a milestone and brief with acceptance criteria, then preview assignments before creating the mission. The preview shows the owners, dependencies and task count without using model calls. Complex briefs add QA and release review when automatic delegation is selected. The optional independent concept tasks can be compared side by side in the Meeting Room.

The Meeting Room displays completed planning turns and their handoffs. Approving the plan releases delivery work. Accepting deliverables records the CEO decision. File edits, permanent uploads and publication have separate gates. A scheduled mission starts at the selected UTC time when the app is running, the queue is open and provider budgets allow work. Its deadline appears in the roadmap and overdue status. Model and request caps are in **Settings → AI models and limits**.

The Academy handbooks are under **Agents**. **Second Brain → Activity** records the handbook revision and project notes used for an assignment. Use **Second Brain** to record verified project corrections. Matching corrections take precedence over older reference notes in later work.

## Run an isolated file check

Open **Workflow → Checkpoints** and save existing project text paths, one per line. Select a checkpoint and a file to compare its contents with the current version. Restore checks the exact current file fingerprint from that comparison.

Create an isolated workspace from the checkpoint in **Experimental Laboratory**. It has a separate project, vault and launcher profile. Run syntax checks on those files and review each result. JSON is checked locally. Set `AE_LUAU_COMPILE` to the absolute path of an installed official `luau-compile` executable to check Luau source. The check compiles without running gameplay. A live session can open the lab as a separate Ae Studio workspace.

## Review department outputs

Use the Researcher card in **Workflow → Company** for an owner-supplied public query and its sources. The separate Tavily request limit is shown there. **Studio → Effects & audio** opens Artist recipes and the four-turn VFX/SFX discussion. Approving a recipe produces a local PNG or WAV. Use **Studio → Integrations** to stage the asset, inspect the exact staged image and destination, and explicitly approve or reject. Studio MCP status reads only status capabilities present in the owner's allowlist and the discovered server schema.

## Reuse a saved file

In **Library**, select a project asset or script and expand **Reusable assets and scripts**. Save the selected file to create a fingerprinted copy. Choose that saved entry and give it a new project-relative path to copy it into a project. The parent folder must exist. The launcher shares the catalog between projects in the same live profile. Mock and lab profiles have separate catalogs.

The human user is the boss. 12 existing agents are available; no new model accounts. Smart keyword-based department selection (override explicitly or full_team) avoids involving everyone on every small task. A deterministic scheduler builds a bounded task DAG without a planning model call. Each chosen department contributes a planning response and receives a predecessor handoff; a coordinator consolidates the plan. Paired VFX/SFX get a two-way revision. Delivery is locked by SQL until owner approves the exact planning snapshot. Selected leads then deliver proposals; Codex consumes other lead handoffs for integration. QA pair by default or all six simulated reviewers on request; these are advisory, not actual playtests. Boss reviews final delivery and accepts/rejects exact snapshot. File proposal staging for mission tasks requires accepted delivery and existing separate owner apply approval. Rejected missions cancel queued/running tasks and block retries. Owner can still use emergency stop globally.

POST /v1/studio/missions with {"brief":"Roblox combat with VFX and audio","full_team":true,"qa":"all"} or {"brief":"Roblox inventory","departments":["codex"],"qa":"none"}. Defaults: automatic department selection, QA pair, 12 task limit (20 for full_team). Optional max_tasks 1–20; if plan exceeds budget it is rejected, not silently truncated. Full team plus all QA currently uses 18 tasks. The limit counts scheduled tasks, not actual tokens or upstream attempts. Existing global daily request limit applies; fallback attempts and owner retries may consume more. No provider calls are made to allocate the deterministic plan.

GET /v1/studio/missions lists missions; GET /v1/studio/missions/{id} returns every task/agent/status/result, plan_ready, delivery_ready and snapshot hashes. POST /v1/studio/missions/{id}/decision {"phase":"plan","decision":"approve","snapshot_hash":"<plan_hash>"} unlocks delivery only when planning completed. For final delivery use phase delivery and delivery_hash. Reject supported for either phase, requiring current snapshot. Mock missions are labeled mock. Acceptance does not mean code was implemented, audio rendered or games published.

Context is bounded: each dependency is labeled with owner and ID, excerpts share an 8000-character budget, newest first. Existing scoped Obsidian retrieval and handoff remain. Planning prompts request concise decisions first; only relevant core skills are injected. All agents are still advisory under existing permissions. No unrestricted autonomous editing, true parallel execution or guaranteed token reduction. One worker by default. Actual project implementation, rendered VFX/SFX (use separate audiovisual workflow), live playtesting, GUI/group chat integration and provider verification are still needed. Do not claim the simulated reviewer outputs are human feedback.

Frontend: use existing Workflow/Agents page, expose mission setup, department list, actual planning replies, boss approval buttons bound to snapshot hashes, delivery evidence and stop controls. No extra page or fake chat. No frontend edits in this commit. Run Rust unit tests, full desktop tests and HTTP smoke; no compilation or live provider calls performed by author.
