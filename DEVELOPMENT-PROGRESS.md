# Ae Studio development progress

## Windows CI regression on 2026-12-03

Run [47030823964](https://github.com/edubuddy-ais/ae-studio/actions/runs/47030823964/job/143994956875) failed Windows Studio preflight with `Unsafe Company regression directory` at `tools/desktop_tools.py:260`. GitHub published the source annotation. The full log archive returned HTTP 403. Windows can canonicalize the temporary workspace path differently from the input spelling. Regression setup now resolves the workspace root first and still refuses a redirected regression directory. All eight Studio session tests and 28 Python tests passed locally on Linux, including the original preflight and new path alias and redirection cases. Both CI matrix jobs now run independently.

## 2026-12-03 · Source verification, project memory and textured previews

- Rojo gameplay tests now check the selected Studio instance and the exact server script source before and after play. A missing or incompatible readback blocks verification.
- Applied standalone Luau regression results create content-addressed Obsidian receipts. Retrieval detects a changed project file and excludes altered receipts.
- The existing Blender snapshot renderer now carries UVs and bounded packed textures into the native orbit preview. A real Blender test exported and reimported an embedded-texture GLB and checked its thumbnail pixels and UVs.
- The Windows GNU release cross-build produces all three executables. The GNU backend imports the MinGW C++ runtime. Native Windows execution and the existing MSVC release path require separate validation.

The pre-push verification reran the locked builds, 48 Rust tests, 26 Python tests, SQLite workflow check, and backend HTTP and gateway smoke suites successfully. The operations suite also passed with real Blender and Luau, including fixture-driven PC/mobile repair and retest. The flame-katana live acceptance attempt remains blocked at provider execution and Studio integration.

## 2026-12-02 · Company execution and verification

- Settings and onboarding share the official Claude Code and Codex session workflow. Account status and inference success are tracked separately. The optional usage test requires owner confirmation.
- Removed retired reviewer routes, launcher switches, current setup instructions and legacy mascot selection. Saved caps migrate independently. A retired reviewer selection blocks until the owner selects a replacement. Legacy secret names remain in redaction and subprocess filtering.
- The director can route through eligible subscription CLIs and stage a new Rojo-mapped server script. Scoped proposals check the mapping and source fingerprint. New files use no-overwrite installation and support rollback.
- Added official Studio window discovery, project-scoped selection, and GUI configuration of startup regression assertions. The test runner owns play, capture, console checks, stop, and recovery. Custom profiles continue to support scripted input sequences.
- Added a bounded static Luau health scan and on-demand NVIDIA driver sampling. Reports identify the source snapshot and return GPU metrics only when the driver produces a valid measurement.
- A real Rojo build, Luau compiler run, and Blender export succeeded on Linux. The full prompt produced a mission in a disposable project. Live provider collaboration, Studio gameplay, physical-device testing, and release verification remain open.



## Verified checkpoint

The repository began with a README. The supplied v0.5 kit supplied the native Rust desktop, backend, Python helpers, tests, and Roblox Mastery knowledge pack. The original kit remains available as a rollback baseline. The concept images, mascot references, and video were reviewed locally. Reference media stays with the original kit pending a rights review.

- The desktop and backend build from `Cargo.lock`. The mock launcher uses its own project, vault, and editable knowledge copy. The backend binds its SQLite directory to a project, vault, and execution mode, and refuses a concurrent backend using that directory.
- A task now uses the same vault retrieval for its context and event log. Handoffs are written as complete Markdown files before completion, and finalization respects a cancellation recorded before the task finishes.
- The native shell has a monochrome gradient and a persistent session indicator. The network and helper threads wake the UI when they have results. Minimized windows suspend scheduled refresh and mascot animation.
- HTTP tests verify bearer authorization, mock isolation, vault handoffs, workflow dependencies, queued cancellation and retry, stale file approvals, owner apply and rollback, restart, and WAV generation. The loopback gateway fixture uses temporary data and vault paths.
- The Windows/Linux CI definition uses locked dependencies, runs both HTTP fixtures, and collects the two tested Windows executables as a CI artifact.
- Settings can verify a pasted or configured key and list models from Gemini, Groq, or a loopback FreeLLMAPI gateway. Recognized prefixes select one provider. Discovery leaves inference settings unchanged and returns no billing claims.
- The stdio MCP bridge rejects references to known Ae Studio credentials in subprocess arguments, filters those names from the child environment, and releases its reader on normal close.
- Playtests redact configured credentials from captured text, check cancellation before starting and capturing evidence, and require the backend to accept the handoff before reporting a review as ready.

## Validation

- Linux x64, Rust 1.100.1. Release build of both binaries passed. Eight Rust tests, eleven Python fixture tests, and both HTTP smoke tests passed. The loopback gateway fixture covers provider detection, rejecting mismatched prefixes without making a gateway request, listing models, omitting echoed keys, and preserving the existing inference route.
- In the native Linux desktop window, all eight navigation pages opened. A task submitted from Overview was processed by the local backend and reached completed state in SQLite with a mock result.
- Settings accepted a fixture key through the masked input and displayed two model IDs from a loopback gateway. The key field cleared after submission.
- Blender 4.3.2 ran in the background. The sample generated a `.blend` file, inspection data, a preview with 84 material-colored triangles, and GLB and FBX files with valid headers.
- A 12-second idle sample on the Linux software-rendered display measured the UI at 86.0 MiB RSS and 2.75% of one CPU, and the backend at 5.7 MiB RSS and 0.25%. This sample does not establish performance on the target Windows laptop.
- The known credential-pattern scan did not flag tracked project content. The kit says to revoke the previously exposed Groq key before configuring a replacement.

## Native presentation redesign

The eight existing pages now use a shared egui library for brushed-metal textures, gradient meshes, icons, raised controls, rounded panels, focus outlines, and page transitions. Overview and Settings were rebuilt and compared against the supplied images before extending the shared design to other pages. The mock workspace uses original concept artwork and actual task data. The Claude, Codex, and Gemini pixel sprites are drawn from the supplied mascot direction.

Settings groups account sign-in, masked key discovery, workspace details, and preferences. Raw service responses and workflow JSON import are under Advanced diagnostics. Workflow steps, playtest reports, vault results, and project assets use labeled rows and detail views. The Studio inspector and Library keep project previews in full color.

The Linux release build, eight Rust tests, eleven Python fixture tests, and both HTTP smoke tests passed. Native display checks covered all eight pages at 1460 × 870, compact Overview and Settings at 900 × 690, mock task submission, both account commands with local terminal fixtures, masked model discovery against a loopback gateway, vault search, and full-color Library and Studio previews. Windows display and live account authentication remain unverified.

## Connection, orchestration and workspace phase

- Settings activates a model only from a fresh connection check. A reviewer route requires explicit free-only confirmation. Disconnecting a selected reviewer blocks inference instead of falling back. Windows connections use current-user DPAPI. Other platforms retain the key only for the backend session. Authentication and inference were exercised against a real local HTTP fixture, not an upstream model account.
- Official Claude and Codex CLI enablement checks the executable's sign-in status before allowing advisory requests. CLI prompts go through stdin, output is bounded, and unrelated application credentials are removed. The Linux fixture exercised the actual subprocess and checked specialist instructions and vault context.
- Specialist profiles inherit one lead connection and approved shared skills. Identical outstanding tasks coalesce, and an active specialist cannot be edited or deleted. Asset operations respect the single-worker queue and exclusive helper reservation.
- The Obsidian-compatible vault index bounds cached Markdown and excludes sibling project folders. It retrieves real notes and handoffs before task execution. Verified notes have revision checks and retain previous Markdown. The live local smoke test verified these files, linked notes and project isolation.
- Playtesting sends consented embedded frames through the backend to the chosen reviewer route. API keys stay out of the playtest helper. Loopback tests verified frame routing, the report gate and the absence of fallback. Real Roblox Studio sessions were not available.
- CPU and RAM use a shared sampler. The memory gate remains configurable and defaults to 512 MiB available. The target Windows workload and GPU budget are still unmeasured.

Linux verification passed for the locked release build, eight Rust tests, eleven Python tests, and three HTTP/integration suites. The full operations suite used Blender 4.3.2 to generate a scene, inspect it, produce an 84-triangle preview and validate GLB and FBX exports. The launcher started both isolated workspaces in the native Linux bundle check. See [FUNCTIONAL-AUDIT.md](FUNCTIONAL-AUDIT.md) for each page, route group and outstanding requirement.

## Roadmap and release gates

1. Verify Windows x64 CI and the desktop launcher on Windows. Test DPAPI behavior, process containment, and shutdown during external work.
2. Complete connection onboarding and configurable agent profiles. Verify model discovery with real credentials, connect the selected key and model to inference, add secure multi-key storage, and enforce confirmed free reviewer routes. Exercise cancellation and quotas with controlled requests.
3. Extend task ownership and file locking, replay-safe approvals, and project-scoped vault indexing and verification. Verify recovery across process restarts.
4. Verify live Roblox Studio and ForgeGUI MCP schemas, scoped tool permissions, and six evidence-based PC/mobile playtests in a disposable place. Validate rigging, textured previews and exports in Studio. Uploads require separate owner approval.
5. Continue the eight-page design work, integrate the original mascot artwork where rights allow, and finish the asset editors. Measure CPU, RAM, and VRAM on the target Windows laptop with Roblox Studio, Discord, and Chrome open.
6. Package and test the portable build and `AeStudio-Setup.exe` on clean Windows. Check first launch, updates, crash recovery, and uninstall. Publish only after the release gates are verified and the owner approves.

Live provider calls, Obsidian application integration, Roblox Studio, real device behavior, Windows installation, and public release remain unverified. The mock workflow uses local Markdown files and does not require an Obsidian process.

## Company roster and provider integration

- Integrated the 24 built-in agents, department-specific vault retrieval, mission planning, usage settings, and approval routes from main with the connection and specialist profile work. Focused and full-team plans retain one worker and request limits. Managed reviewer connections also serve specialists by default, with a lower output cap for the lightweight worker.
- Added recognition of OpenRouter keys and a separate key status check. Model selection only accepts catalog entries marked free with explicit zero pricing. Text and vision requests apply zero-price routing constraints. Unit tests verify the model filter. Upstream account authentication, billing and inference are pending.
- The combined source passed the locked Linux release build, 28 Rust tests, 11 Python tests, and three localhost HTTP and operations suites. These cover account discovery and routing with a fixture, CLI subprocess arguments, mission planning, request caps, tool exclusion, actual vault files and Blender 4.3.2 scene generation, inspection, mesh preview and GLB and FBX export. Both Linux launcher modes passed startup checks with a path containing spaces.

## Windows packaging phase

- Cross-built the three Windows x64 release binaries and created `AeStudio-Setup.exe`, a portable ZIP and SHA-256 checksums. The installer bundles the native desktop, backend, launcher, tools, templates and a pinned Python runtime with notices. Checksums and portable archive integrity passed.
- Windows CI builds the installer from main and runs a silent install, two isolated launcher modes, a bundled Python import check, and a data-preserving silent uninstall before uploading its artifact. The package installs per user. There is no signing certificate configured.
- Windows resource sampling now uses `GlobalMemoryStatusEx` and `GetSystemTimes` every two seconds at most. CPU percentage becomes available after two samples. The Windows resource smoke test checks CPU range and available physical memory.
- The generated Windows x64 installer passed silent install to a path with spaces under Wine. The installed launcher started live and mock local workspaces, restarted with its DPAPI-protected key, and ran the bundled Python imports. All three HTTP suites passed against the installed Windows backend under Wine, including the encrypted provider credential check. Silent uninstall removed the app and preserved the vault.
- The Windows portable launcher opened the actual desktop window under Wine. The Overview capture showed the eight navigation entries and a connected mock backend, with the workspace cover and mascots rendered.
- Native Windows runner results, production GPU behavior, and performance with Studio, Discord and Chrome on the 8 GB RAM / RTX 3050 target remain release gates. The cloud proxy denied the GitHub Actions status API. A public release has not been published.

## Live local tool verification

- The desktop helper negotiated stdio MCP with the official MCP Filesystem server 2.4.1. It discovered 16 tool schemas, read a file in the disposable project, rejected an out-of-scope read, and blocked a write outside the owner's tool allowlist. Roblox Studio and ForgeGUI schema verification still require those servers.
- The final Linux verification repeated the actual Blender 4.3.2 generate, inspect, preview and export checks. The Windows HTTP tests use the controlled gateway fixture for account and vision behavior.

## Company workspace, Academy and CEO approvals

- **Workflow → Company** displays the persisted roadmap and Meeting Room. Assignment previews show real dependencies and task counts. A stable fingerprint binds the native create action to the preview, and identical open missions are rejected. Planning and delivery approvals use the backend's current snapshots. UTC starts respect the queue and existing provider caps. Milestone deadlines display overdue state. Two optional independent design tasks feed the coordinator and a side-by-side comparison while execution stays single-worker.
- All 24 built-in agents have bounded Academy handbooks. Tasks record the handbook revision before inference, including playtest context retrieval. Custom specialists inherit their lead's handbook. Matching verified Obsidian corrections are prioritized for subsequent assignments. The evidence board orders applied file receipts and CEO-accepted mission deliverables and excludes mock tasks.
- The native Linux window test exercised the entire mission control path with an isolated mock backend. HTTP tests exercised scheduled queue exclusion and exact CEO approvals. The live-mode loopback fixture verified persistence, model routing and an evidence-board entry.

## Experimental Laboratory and department tools

- Checkpoints save up to 20 selected project text files. Before/current comparisons bind the current hash to a per-file atomic restore. Lab copies are physically separate and include a fresh project and vault profile. Local tests verified stale restore rejection, copy independence, independent launcher startup, and Luau and JSON syntax checks. The official Luau 0.748 compiler detected an invalid edit and passed the exact restored source.
- The desktop exposes Researcher requests and results, Artist recipe review and local PNG rendering, VFX/SFX discussion and approved WAV rendering, Roblox upload staging and a staged PNG thumbnail, receipt refresh, explicit access grants and integration proposals. Live local fixtures produced PNG and WAV bytes and tested upload staging and stale approvals. No external Roblox upload was made.
- Studio status queries the allowlisted, discovered read-only MCP capabilities. A local stdio fixture verified the response and denied an unapproved tool. Studio/ForgeGUI schemas and upstream accounts still require an actual connected environment.
- Linux verification passed 29 Rust tests, 12 Python tests and three HTTP integration suites, including actual Blender and Luau runs. The Windows x64 cross-target Cargo check passed. Routine CI pushes keep Windows and Linux tests active. Installer packaging now requires explicit workflow dispatch. No installer was rebuilt in this phase.

## Reusable library

- **Library → Reusable assets and scripts** saves explicit project selections as exact, deduplicated copies. The catalog is shared within a launcher profile, with mock and laboratory catalogs scoped separately. Copying requires the saved SHA-256 fingerprint and a new project-relative destination. The operation refuses existing targets and uses no model calls.
- Local tests verified byte-identical Luau and PNG copies, uppercase extensions, stale fingerprints, traversal rejection and overwrite protection. A separate test saved a script from one backend and reused it from a distinct project backend sharing the same profile catalog.

## CEO chat and mission orchestration

- Overview gained a persistent company conversation, natural-language routing, a task budget, actual agent output, approval snapshots, execution logs, and scoped pause, resume, stop and redirect. A redirect binds to the active revision and invalidates the superseded mission's open approval while preserving earlier records and other missions.
- Solo, Economy, Team and Quality share the existing provider settings and single worker. The initial bounded project scan and optional text or image references are recorded with the mission. Material shared with model calls comes from the existing Academy, Obsidian, mission evidence and handoff pipeline.
- Team and Quality can add up to two new specialist assignments within the existing budget. Assistance is nonrecursive and duplicate expertise is rejected. CEO review notes and completed assistance handoffs reach the delivery context. Only a CEO decision advances the exact review snapshot.
- An optional read-only Studio status probe uses the existing schema-discovering MCP helper and a backend reservation. The probe reports blocked and unobserved states directly. Upstream Studio writes, full scene inspection, autonomous development and gameplay regression remain open.
- The native Overview test submitted a CEO prompt, inspected the resulting assignments, and accepted both exact review snapshots in an isolated mock workspace. HTTP tests verified restart recovery, mission isolation, revision conflicts, scoped file references and a live-mode local gateway call. A stdio fixture verified the Studio probe and the active-tool guard. Linux passed 29 Rust tests, 12 Python tests and all three HTTP suites. The Windows x64 cross-target check passed.

## Orchestration acceptance audit

- Visual requests use the bounded project inventory to add modeling, scripting, VFX and SFX roles where supported by observed file types. This is deterministic routing over request and file evidence. The existing read-only Studio status probe remains separate from scene and gameplay inspection.
- Academy retrieval prefers the exact agent ID file in the configured Obsidian folder. It logs the vault-relative source and full-file SHA-256 revision, sends a bounded redacted excerpt, and falls back to the embedded handbook when the file is absent.
- A CEO can explicitly send attached PNG and JPEG images through the configured vision reviewer. One planning turn uses that route under its existing request budget. Changed images fail their approved fingerprint check. The loopback test checked the delivered bytes.
- Company chat labels accepted proposals as advisory. Applying an approved company Luau proposal uses the configured compiler before writing, records the exact content hash and syntax outcome, and preserves the existing rollback journal. The local end-to-end test rejected invalid source, applied a corrected proposal and rolled back the file. Historical receipts inform later discussion with their original evidence scope.
- Live Studio scene inspection and writes, autonomous development and repair, gameplay regression tests, mission-driven Blender and Roblox asset integration, difficulty-based model selection, and advanced rigging workflows remain open. The single-prompt live Roblox acceptance test has not run.

## Project Director and team scheduling

- Overview centers Company chat. Agents shows the roster once with statuses, recent results and Inspect links. Advanced Settings owns custom specialist profiles. Workflow still supports optional manual assignment.
- Team and Quality ask the configured free reviewer for one bounded task plan. The director validates identities, availability, unique owners and backward-only dependencies before queueing. Provider errors, timeouts and invalid output use local routing and keep the reason visible. Existing model choices and request accounting are preserved.
- The scheduler supports an opt-in second worker for independent advisory company tasks. Same-agent tasks, native leads, external tools, blocked dependencies and conflicting resources remain exclusive under the existing guards.
- A director-planned delivery can add one advisory correction and QA recheck when QA identifies a defect in a completed delivery dependency. The new tasks inherit that dependency and the existing company approvals. Gameplay execution still requires an actual connected tool environment.
- Verification passed 31 Rust tests, 12 Python tests, three HTTP integration suites, the Linux release build and the Windows x64 cross-target check. A native desktop session submitted an inventory prompt in an isolated mock workspace and showed Codex and QA assignments. An HTTP loopback provider fixture verified model-plan delegation, concurrent independent requests, dependency gating, and one correction and recheck. Local integration exercised real Blender and Luau tooling. Authenticated provider execution and live Roblox Studio gameplay were unavailable in this environment.

## Company workspace rework

- The native desktop opens on Home with company chat. Projects exposes development history, checkpoints, tools and playtesting. Company renders a six-floor pixel office from the existing employee roster and task records. My Team, Knowledge, Assets and Settings complete the seven primary destinations. The installed launcher can save a project and vault selection for its next launch. Each project keeps its original isolated history.
- Company supports employee selection, floor focus, zoom, drag, follow, fullscreen, message bubbles, task history and reduced motion. Office activity uses the live task snapshot. Planning routes employees through the elevator to the conference floor. Advisory responses use discussion or thinking poses. A live external test can use a test pose. Missing, stale and mock observations suppress work poses. Ten configurable transparent mascot families have 48-pixel frames. The native renderer draws only the selected page.
- Auto uses the Director and a compact local route for simple Light Worker assignments. Quick, Studio, Deep, Creative, Debug and Review select different collaboration policies. Saved Solo, Economy, Team and Quality API modes remain readable. Settings can explicitly share a connected Claude or Codex account between the Director and text specialists. Native calls are serialized and use the configured model, reasoning effort and provider cap. Simulated playtesters retain their separate reviewer route.
- A CEO can scope a proposed change to one fully included Luau attachment. The delivery uses its original digest, records real compiler diagnostics when configured, and may ask Codex for one syntax correction and recheck. Staging an accepted response opens the existing file approval flow. Approval and rollback use the existing file journal. Syntax checks provide no gameplay evidence.
- Artist icon deliveries can produce a renderable recipe in the mission. The owner can open that exact delivery and render it after acceptance. Generated PNG and audiovisual WAV receipts appear in Assets with a project-scoped, digest-checked export into a new file. Historical files without a render receipt remain accessible from their existing output folders.
- Blender can generate six-part and fifteen-part weighted armature templates, animate named bones and export FBX and GLB. Company image analysis can use an approved GIF, MP4 or WebM through FFmpeg. It samples up to three opening frames within six seconds. Audio and the remainder of the clip require separate review.
- Obsidian search includes bounded, overlapping excerpts and Markdown tags. Notes outside the four-MiB full-text cache remain searchable using compact signatures and source verification. Verified project notes support loading, revision-checked editing and archival. Project memory retrieval excludes archived notes.
- A trusted MCP server configuration can specify up to three read-only inspection calls in `companyInspection.reads`, each with `tool` and `arguments`. Set `companyInspection.project` to the absolute local project path. Inspection also requires the server allowlist, matching properties in the discovered schema and a successful tool result. The remote Studio instance must be selected in the user's Studio environment. Live Studio mutations, avatar import, runtime asset loading, GPU performance and end-to-end gameplay remain unverified.

### Verification

The Linux desktop release built, the Windows x64 cross-target check passed, and 33 Rust tests, 13 Python tests and all three HTTP integration suites passed. A native desktop session opened all seven pages and selected an employee from My Team to inspect their office view. The office uses a native egui canvas with fixed walking lanes and elevator waypoints.

The company integration used loopback model responses and a CLI fixture. An invalid proposed Luau script produced a real compiler diagnostic, exactly one targeted correction, a successful recheck, scoped approval, application and rollback. Other checks covered stale-file rejection, concurrent assignments, dependency gating, exact PNG export, reference bytes reaching the reviewer and QA receiving its own handbook through a shared CLI. Actual Blender processes generated both armatures and animated GLB and FBX files. FFmpeg decoded an actual animated GIF. Studio schema discovery used a stdio fixture.

An additional disposable mission used the installed official Codex CLI. Account sign-in succeeded. The provider connection failed with HTTP CONNECT 403 through the cloud proxy, and the task timed out before a model response. The project file remained unchanged. No live Roblox Studio or authenticated multi-agent gameplay run was available. The Windows installer was not rebuilt for this revision.

## Windows handbook fix and scoped Blender delivery

- Embedded Academy Markdown is read line by line. Windows CRLF checkout used to leave a carriage return on the heading ID, causing Claude and every other embedded handbook lookup to fail. The regression test compares all 24 built-in handbooks with CRLF input.
- Accepted company deliveries can now turn a Claude model or animation recipe into a GLB. The owner reviews the exact recipe revision before rendering. Ae Studio reserves the existing exclusive tool slot, launches Blender with the bundled declarative helpers, validates the generated file, and records it in the project Assets gallery. Artist recipes now have an optional rendered preview before the owner saves an approved PNG.
- The office sequences elevator trips through a single reservation. Movement and work animations have separate timing, and the elevator car and active equipment render as layers. Speech previews use the latest completed assignment for the selected employee. Horizontal traffic still uses fixed lanes.
- Local file changes and asset generation have owner approval paths. Live Roblox Studio writes, Ropilot, end-to-end gameplay regression, Roblox import and publishing remain separate integration gates.

The Linux release build, 34 Rust tests, 13 Python tests and three HTTP suites passed. The integration exercised a real Blender export from an accepted CLI fixture recipe, a rendered Artist preview, real Luau compilation and rollback, and fixture-based specialist routing and QA. A native desktop session opened all seven pages and selected an employee. The Windows x64 cross-build produced all three binaries, and all 34 Windows Rust tests passed under Wine. The installer and portable ZIP built and passed checksum verification. The installer lifecycle and hosted Windows CI remain unconfirmed. GitHub Actions access returned 403. The signed-in Codex CLI still encountered an upstream proxy 403 during inference. Roblox Studio and Ropilot were unavailable.

## CRLF regression and scripted Studio checks

- Reproduced the Academy test failure from a CRLF checkout. The test converted each LF to CRLF even when a carriage return was already present. The test now starts from LF and compares both line-ending variants against all 24 handbook bodies and revisions.
- Playtesting profiles can run a single deterministic Studio regression with an approved input sequence and checks for fresh console markers. The helper compares evidence with the pre-play console, records results locally, and uses zero model requests. Profiles can select an owner-configured Studio-compatible MCP server. The helper checks the tool allowlist and the discovered argument fields, types and enum values before play.
- The Company page spaces waiting employees at elevator landings. Recipe drafting, artwork drafting and research have their own task-driven poses. The existing exclusive elevator and Blender delivery paths remain in use.
- Main-branch Windows CI now runs the installer smoke test after the Rust and HTTP suites. The installer test has process timeouts and checks that uninstall leaves an actual vault note intact.
- The Linux release build, 34 Rust tests, 15 Python tests and three HTTP suites passed. Real Blender generation and Luau compilation exercised the existing integrations. The scripted Studio workflow used a real backend and stdio transport with a Studio fixture. The Windows x64 cross-build, all 34 Windows Rust tests under Wine with CRLF handbook bytes, and installer and ZIP checksum checks passed. A hosted Actions status lookup returned 403, and an authenticated Codex inference probe encountered proxy HTTP 403. Live Studio, Ropilot, automatic insertion and Roblox runtime acceptance remain open.

## DRZ Collective visual rebrand

- Used the official supplied mark for the native window, sidebar and installer. The Windows launcher and desktop embed the icon. The installer and Start menu use DRZ Collective branding. The legacy app-data directory and configuration keys preserve access to existing workspaces and credentials.
- Added Sunset and Night palettes and distinct studio and skyline artwork. The navigation, Company lighting and Home scene crossfade over 250 ms. The launcher shares the saved appearance across projects within each live or mock profile. Reduced motion disables theme transitions and ambient sprite animation.
- Added a wider Home layout with chat and live task summaries, Team search and hover mascots. The Company scene preserves existing task-driven animations, workstations and elevator logic.
- Captured and reviewed all seven native pages in both themes at 1460 × 870, inspected Home at 870 × 600 and verified that Night persisted after restart. Windows x64 binaries and the renamed installer cross-built, and the package checksums passed. This phase retains the existing project inventory, vault and asset tools. Advanced media playback, a full replacement of the project and asset galleries, Windows DPI validation, live Roblox Studio workflows and the native installer lifecycle remain open.

Linux verification passed 34 Rust tests, 15 Python tests and all three HTTP suites, including real Blender and Luau execution and fixture-backed model and Studio calls.

## DRZ Collective project asset gallery

Assets now uses scrollable cards and type filters for the existing project inventory. A bounded background worker creates thumbnails for visible image cards, and rescans invalidate that cache. Selecting a script displays its source inline while keeping the existing editor entry point. Native verification used real PNG and JPG files and read source from a nested uppercase Luau filename. The operations suite checked an invalid uppercase Luau proposal, successful application of the corrected file and rollback. Linux passed 34 Rust tests and all three HTTP suites.

## DRZ Collective visual refinement

Home now uses detailed rooftop studio artwork in Sunset and Night, with mascot shortcuts that open the corresponding employee in Company. Short windows use a compact banner so the chat action stays visible. Shared panels, navigation and team portraits use layered gradients, shadows and tinted highlights. The Company floor signs now focus the camera on the selected floor.

The native Linux desktop build and all 34 Rust tests passed. Captured the seven pages in both themes, checked Home at 870 × 600, and exercised the floor sign and mascot navigation with the local backend running.

## DRZ Collective chat composer

Home uses a single rounded composer with a growing multiline editor, a compact tool row, and suggested actions below. Attachment and media menus browse the project inventory or accept pasted project-relative paths. Attached PNG and JPEG files have removable thumbnail chips. The media analysis, Studio inspection, public research and script proposal options still use the existing chat request. Plus Jakarta Sans is bundled in regular, medium and semibold with its font license.

On native Linux, reviewed Sunset and Night at 1460 × 870 and the compact layout at 870 × 600. Verified attachment selection and removal, multiline growth, Quick mode, keyboard submission and a follow-up with an image sent through the arrow button. The local backend recorded both revisions and the image analysis request with the task queue paused. All 34 Rust tests and the HTTP smoke suite passed.

## Autonomous company upgrade, stability and scoped delivery

- **Stability and packaging.** The workspace smoke test now compares directory identity on Windows, where Rust can return verbatim paths with a `\\?\` prefix. It checks round-trip persistence, rejects nested or identical folders, and confirms the active backend keeps its original project. The installer test checks that normal and verbatim spellings open the same per-project data after a switch. The bundle includes the Plus Jakarta Sans license, and the launcher attempts to stop the queue after an unexpected UI exit.
- **Delegation and collaboration.** The exact fire-sword acceptance prompt produces a bounded plan with game design, modeling, VFX, SFX, code, security, performance and QA. The local plan lets modeling and VFX planning proceed independently after the game-design handoff. Audio depends on the initial VFX work, code delivery depends on modeling, and QA reviews delivery dependencies. Locally routed company missions can request one bounded correction and recheck. Release review waits for that recheck and receives its actual handoff.
- **Scoped execution and evidence.** Accepting a Codex delivery automatically stages the newest scoped replacement when its exact bytes passed the local Luau compiler. Writing still requires separate file approval and a matching base hash. Company chat shows pending, recorded and rolled-back writes. Repeated Blender approval reuses a GLB only when it matches its project-scoped receipt. A changed export is regenerated through Blender.
- **Verified locally.** The Linux release built and passed 34 Rust tests, 15 Python tests and three HTTP suites. The launcher passed live and mock startup, project switching and restart in a disposable packaged layout. Integration tests ran the real Luau compiler, wrote and rolled back a disposable script, ran real Blender GLB and FBX exports with bound R6/R15 rigs and bone animation, rendered PNG and WAV files, and regenerated a modified GLB. Provider routing, concurrency, QA proposals and Studio transport used fixtures. The fire-sword test verifies delegation and dependency structure only.
- **Windows release verification.** The x64 GNU cross-build produced all three executables. Under Wine the Windows Rust binary reported all 34 tests passed. The NSIS installer payload, portable ZIP and SHA-256 checks passed. The Windows HTTP suites did not finish under Wine, and installer install, startup and uninstall remain unverified. GitHub Actions status returned HTTP 403.
- **Live blockers and incomplete scope.** The official Codex CLI confirmed sign-in. A read-only inference probe reached the proxy and failed with HTTP CONNECT 403. This environment has no live Studio/Ropilot connection, configured phone endpoint or ElevenLabs key. End-to-end fire-sword production, live Roblox insertion and gameplay QA, Local AI Device support, semantic memory, the full modeling/animation/VFX/audio editors, and target-laptop performance verification remain open.

## Long company prompts

The chat accepts 20,000 Unicode characters. Pasted text above the limit stays editable with sending disabled. The composer keeps its scrollable input and shows a character counter from 18,000 characters. Drafts and the selected conversation are saved in the current workspace. Exact submitted text, subject to existing credential redaction, is stored with its conversation revision.

Long instructions are divided into numbered UTF-8-safe sections with role-based planning assignments. Downstream work waits for every section handoff. An oversized or explicitly incomplete handoff blocks downstream work and keeps the source available for retry. Context checks use a conservative byte estimate of the assembled request, including retrieved knowledge and handoffs. Operators can set `AE_MODEL_CONTEXT_TOKENS` for the default and `AE_MODEL_CONTEXT_WINDOWS` to a JSON object mapping exact model IDs to token windows. Limits are estimates for providers that do not advertise windows.

Native Linux clipboard tests pasted 10,000 and 20,000 characters and verified the saved drafts character for character. The 20,000-character draft also reached the local chat endpoint intact. HTTP tests verified exact 10,000-character and 20,000-character persistence, Unicode JSON escapes, rejection above the limit, role-specific delegation, and resuming the same queued sections after a restart. The 34 Rust tests and all three HTTP suites passed. Long-prompt planning and provider behavior were exercised with local or fixture routes.

## Installer compatibility, tool setup and worker capacity

- **Windows packaging.** Reproduced the reported NSIS architecture failure with NSIS 3.08 and an x86-only stub directory. The installer now uses the standard Unicode launcher stub, checks for 64-bit Windows, and preserves the existing uninstall registry view. Packaging validates that the application and bundled Python executables are x64. The Windows smoke test also reinstalls over the same program directory, checks that workspace databases and DPAPI keys are unchanged, and launches the portable bundle.
- **Studio and MCP.** The Project tools card now distinguishes executables found on PATH, missing configured paths, and MCP configuration whose connection has not been checked. Company inspection can use the trusted server named by `AE_COMPANY_STUDIO_SERVER` instead of the default `Roblox_Studio`. A project-matched `companyInspection.select` can pin an explicitly approved Studio instance before project reads. Single calls and scenarios validate the current server schemas and allowlist first. Invalid later steps block the entire scenario before any tool call. Inspection errors identify the configuration, executable, server, or timeout stage without including private paths.
- **Resource management.** The worker ceiling remains opt-in through `AE_COMPANY_WORKERS`. On low memory the scheduler stops claiming new work. High CPU or limited memory headroom lowers two-worker capacity to one without cancelling running work. `NEXUS_PARALLEL_CPU_PERCENT` configures the CPU threshold. The Home status card reports both effective and configured worker capacity.
- **Verification.** The Linux release build passed 35 Rust tests, 17 Python tests and the three HTTP suites. A disposable packaged launcher passed live/mock startup, workspace switching and restart. Integration checks exercised real Blender export, Luau compilation and rollback, and local PNG/WAV renderers. The exact flame-katana prompt was verified through planning and dependency creation. Studio MCP, model routing, parallel collaboration, and the bounded QA correction loop used fixtures.
- **Release gates.** Windows x64 executables, the NSIS installer and the portable archive built using the reproduced x86-only NSIS setup. Both archives passed integrity and SHA-256 checks. Wine failed to launch the installer with a loader memory error. Native Windows installation, upgrade, portable launch and uninstallation remain unverified. The GitHub Actions status endpoint returned HTTP 403.
- **Incomplete acceptance.** No live Roblox Studio or Ropilot connection was available. Rojo detection is implemented, while a mediated Rojo build and deployment flow remains open. The flame-katana mission has no verified Studio insertion, gameplay run or automatic runtime fix and retest. Semantic employee memory, the full creative editors, and GPU and provider-aware resource scheduling remain incomplete.

## Scoped runtime correction and Blender model previews

- Company missions can attach a declarative standalone Luau suite alongside one scoped script. The original suite is stored in the revision. Real embedded Luau runs the candidate in a fresh restricted VM per case, with memory and VM interrupt bounds and no filesystem, Roblox APIs or arbitrary host tools. A failure can request one correction. The exact replacement is retested during delivery and again before a separately approved file write. Runtime and syntax receipts stay distinct in the mission log and are available in later company handoffs.
- Blender recipes now support bounded custom indexed meshes with triangle or quad faces, materials, and binding to the existing R6/R15 armatures. The generated Assets card can create an orbit snapshot of a digest-matched, embedded, untextured GLB through Blender. A changed file fails verification.
- Linux passed 36 Rust tests, 17 Python tests and all three HTTP suites. The real Luau VM detected a wrong katana fixture result, verified the corrected result, rejected an incorrect write, and preserved rollback. Real Blender 4.3.2 exported a custom katana mesh with an R6 skin and slash animation, then re-imported it to generate preview geometry. The fixture recipe and model responses were authored test inputs. Other integration paths exercised the official Luau compiler and local PNG and WAV rendering.
- The full flame-katana acceptance remains open. This environment has no connected Roblox Studio or Ropilot session, so Roblox import, the five gameplay abilities, synchronized in-game effects, and live playtest and retest were not verified. Semantic employee memory, comprehensive creative editors, and Windows lifecycle and security release gates remain open. No public release was created.

## Conversation artifact handoffs and concept-aware retrieval

- A company follow-up automatically carries verified asset receipts from CEO-accepted Blender and Artist deliveries in the same project and conversation. The backend checks file bytes and digest before including a receipt and keeps the latest valid output per task. The Company transcript links to the existing Assets entry. The existing owner-approved export checks the digest again before writing an exact copy. These receipts do not grant a model direct filesystem access.
- Vault retrieval now expands a small curated set of Roblox terms, such as rigging and armature or cooldown and debounce. Direct matches carry more weight. Expansion uses the existing index, overflow checks and verified-note priority. It runs locally without an embedding model. Full semantic indexing and employee-specific learning remain open.
- Installer and packaging work were outside this phase. A live Studio or Ropilot session is still required to verify katana insertion, actual gameplay and runtime correction. The standalone Luau and Blender paths can be tested independently.
- Linux passed 37 Rust tests. All three HTTP suites passed, including the operations suite with real Blender and Luau. In a disposable workspace the katana follow-up inherited the verified Blender GLB receipt and exported a byte-identical copy. Model responses, Studio playtest transport and flame-katana planning used fixtures. No full Roblox acceptance run was recorded.

## Cross-mission asset references and QA correction prompts

Assets can attach a generated asset reference to the active Company draft, including a new conversation. The backend verifies the project, asset ID, digest and actual bytes before creating the revision. The reference gives employees the stable artifact ID for the existing approval and export workflow. Duplicate, stale and modified references are rejected.

Locally routed QA tasks now receive the bounded correction instruction when they have a completed implementation dependency. The integration fixture requires that instruction before requesting the correction. The existing one-correction limit and release recheck dependency still apply.

Linux passed 37 Rust tests and all three HTTP suites. The operations suite used real Blender and Luau. A separate mission received the digest of an owner-selected real GLB, and stale, modified and duplicate references were rejected. The QA correction and release recheck passed with fixture model responses. No live Studio gameplay was verified.

## Local chat imports

The composer accepts staged local files and Obsidian folders alongside project references and generated assets. On Windows it uses the native multiple-file and folder dialogs. The clipboard action also has a Ctrl+Shift+I shortcut. Imports run off the UI thread. The message limit is 20 attachments. Configure a smaller limit with `AE_IMPORT_MAX_ATTACHMENTS` and a byte budget with `AE_IMPORT_MAX_MIB` (64 MiB default, 256 MiB maximum).

Staging belongs to the current workspace, uses streaming copies and SHA-256 receipts, and does not execute content. Project and vault extraction reject path traversal, links, duplicate paths and oversized expansion. It preserves Markdown and supported linked assets in a new folder, skipping hidden directories and plugins. Saving to the project will refuse to overwrite an existing file. The shared vault action explicitly authorizes future knowledge retrieval. Imported Academy handbooks are resolved by exact role ID and report their source and revision. Conversation attachments require per-message consent before the backend includes names, excerpts or visual samples in provider requests.

Large text references use bounded query-based retrieval. DOCX text comes from its document XML. PDF text extraction uses optional Poppler. Local video references use optional FFmpeg and FFprobe to sample four positions across the duration. Optional FFmpeg calculates peak and RMS on a bounded audio sample. WAV, MP3 and OGG playback previews use optional FFplay. GLB and Roblox XML include bounded structural metadata. FBX, Blender and binary Roblox containers have header inspection. Full scene decoding, speech transcription and semantic audio analysis remain open. Staged files are retained locally for conversation reuse.

Verification covered 40 Linux backend tests, the desktop tests, the three HTTP suites, and the Windows GNU target check. The Linux desktop staged a real clipboard image and rendered its attachment chip and thumbnail. FFmpeg tests sampled a real MP4 past the eight-second mark and measured levels on a WAV. The loopback provider received the private text only in the consented request. Native Windows picker interaction and live external provider transmission remain unverified.

## DRZ Collective graphical Windows installer

- Replaced NSIS with a per-user x64 Inno Setup wizard. The five screens cover welcome, location and desktop preference, bundled Python and optional integration detection, live install progress, and completion with a direct launch button. The installer uses the official mark, Plus Jakarta Sans, charcoal surfaces, and lavender headings. Setup and uninstall write diagnostic logs.
- The default desktop shortcut and both Start menu shortcuts point directly to the GUI launcher. The packager validates all six transparent ICO sizes and both GUI executable headers before building. Updates reuse the registered program folder and shortcut paths. A failed update restores the program files it replaced. Setup and uninstall keep project data, settings, credentials, and vaults in their existing locations.
- The checksum-pinned Inno Setup 7.1.1 compiler built the x64 installer and portable ZIP. Both passed SHA-256 verification. The six ICO images were present in the cross-built launcher and desktop executable. The Windows CI job now uses the same pinned compiler and captures logs if the installer smoke test fails.
- Wine 11.21 checks passed for a clean five-page install, live progress, launch from the completion button and desktop shortcut, Start menu entries, Installed Apps icon registration, desktop preference persistence and re-enabling, and uninstall cleanup. A forced file collision restored the previous program files. Upgrade and uninstall preserved hashes for a disposable project's files, settings, vault note, SQLite databases, and DPAPI keys. A legacy NSIS registry fixture migrated to the existing folder and kept an unrelated file. Bundled Python imports and portable mock launch also passed. The GNU cross-build used matching MinGW runtime DLLs in the Wine test profile.
- A separate live Wine session verified that setup and uninstall leave the installation intact while DRZ Collective is running. After closing the app, uninstall removed the program directory and shortcuts and retained the mock vault.
- Linux validation passed 42 Rust tests, 17 Python tests, and the backend, gateway, and operations smoke suites. A disposable mock desktop opened successfully. Native Windows CI and Explorer taskbar rendering remain open verification items. The cloud proxy denied access to the GitHub Actions API.

## Scoped Studio sessions and Company regression tasks

- Updated Company inspection and PC/mobile playtest profiles for the current documented explicit `studio_id` contract. Modern calls bind to the configured project and instance and validate discovered schemas. Existing legacy owner profiles still work. Inspection can reconnect once after a dropped read. Playtests verify Edit and Play states, capture screenshots and console assertions, and attempt to restore Edit mode after a lost connection without replaying player input.
- Added receipt-backed Studio edits through the existing owner-approved MCP action. The supported operations are selected scalar Lighting and BasePart properties and creating or rolling back empty managed folders. Each edit saves the original value before writing and separately reads it back. Stale rollback is refused. The Studio engine has not yet verified the fixed Luau adapter.
- The existing Company mission queue can run opt-in PC and mobile scripted regression profiles after plan approval and delivery dependencies. The profile and MCP configuration digests are bound to the mission snapshot. The runner uses the existing tester employee, project handoff and resource gate, performs no inference, and submits only tool evidence. Verified console assertion failures can queue a single triage task. Advisory QA corrections have a configurable 0–3 retry budget, preserve existing records, and retain normal approval gates.
- Linux builds and tests exercise the backend and application contracts. The Studio subprocess fixture covers explicit targeting, dropped read recovery, state-confirmed gameplay evidence, scoped receipts and stale rollback. The operations suite exercises a CEO mission through approval, its queued Studio regression, and triage after a failed assertion. The MCP server and model responses in that suite are fixtures.
- The full acceptance test remains open. No Roblox Studio executable or disposable Studio session was available. The signed-in Codex CLI could not initialize inference in the read-only runtime, and no configured inference keys were exposed. Real Studio schemas and edit behavior, PC/mobile gameplay and engine performance, live provider collaboration, and automatic application and retesting of gameplay repairs are unverified. Console triage and approved repair proposals do not themselves change the open game.

## Scoped Company gameplay and repair verification

- Built on upstream `1fb8bbc`, which includes the scoped Studio session work and the Windows installer wizard.
- Company scoped Luau writes now queue the approved PC and mobile profiles after file approval. Reports bind to the proposal and source digest, and rollback or a superseded Company revision invalidates outstanding work. The session keeps its original project and Studio target.
- A reproducible console or runtime measurement failure can trigger a Codex repair against the exact applied source. Local validation precedes staging. Owner approval of the repair queues a fresh Studio round. The stored mission budget bounds rounds, and failed or uncertain cleanup blocks the result.
- Approved MCP profiles can discover a supported unambiguous play control and basic evidence calls at runtime. The approved profile still supplies the Studio target, expected states, test actions, and acceptance criteria.
- Local provider configuration and quota eligibility filter the model director's specialist roster. Rules-based assignments remain visible when a model plan cannot be obtained. They do not record a provider turn.
- Linux validation passed 43 Rust tests, 22 Python unit tests, the SQLite regression, and the backend, gateway, and operations smoke suites. The Studio and provider fixtures verified the exact katana prompt's delegation plan and a scoped PC/mobile write, failed metric, staged repair, retest, and rollback. The official Luau compiler and local Blender were real. Blender exported and inspected an R6 skinned katana with a slash animation.
- Live verification still requires a disposable Roblox Studio window and compatible MCP server, Rojo or another approved sync path, and authenticated product provider connections. Scoped source verification does not establish which source Roblox Studio loaded. Automatic model insertion, animation asset binding, and end-to-end flame-katana delivery remain open.
- This Linux workspace had no Roblox Studio executable or configured Studio/Ropilot MCP connection and no Rojo executable. The signed-in Codex CLI failed before inference with a read-only filesystem error while starting its app-server client. Claude and other product provider connections were unavailable here.

## Native Claude Code and Codex account setup

- Settings and first launch share the account controls. The official CLIs own credentials and browser authentication. The app rediscovers existing subscription sessions, separates signed-in status from verified inference, and requires consent before an inference test.
- Windows discovery checks PATH, standard native install locations, and the official npm Codex binary layout. Installation runs asynchronously through WinGet for Claude Code and Node.js LTS, or npm for Codex. The official installer window displays progress.
- Custom employee model overrides use the existing project settings store and CLI sandbox. The provider receives the configured model only when running a task.
- Linux verification used fresh disposable npm installations of Claude Code 2.1.332 and Codex 0.172.0 to check CLI compatibility. The real DRZ backend detected Claude signed out and the existing ChatGPT session in installed Codex 0.172.0-alpha.2. The operations fixture covers login cancellation, device authorization, expired and offline sessions, invalid paths, usage limits, logout, and inference consent. Windows package installation and interactive browser completion still require a Windows test machine and signed-in test accounts.
