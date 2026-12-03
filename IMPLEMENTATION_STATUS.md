# DRZ Collective implementation and verification roadmap

## Windows CI regression on 2026-12-03

Run [47030823964](https://github.com/edubuddy-ais/ae-studio/actions/runs/47030823964/job/143994956875) failed Windows Studio preflight with `Unsafe Company regression directory` at `tools/desktop_tools.py:260`. GitHub published the source annotation. The full log archive returned HTTP 403. Windows can canonicalize the temporary workspace path differently from the input spelling. Regression setup now resolves the workspace root first and still refuses a redirected regression directory. All eight Studio session tests and 28 Python tests passed locally on Linux, including the original preflight and new path alias and redirection cases. Both CI matrix jobs now run independently.

Last reviewed on 2026-12-03. The status applies to the whole phase. Individual checks appear in the evidence column.

| Phase | State | Evidence on this checkout | Open acceptance gate |
| --- | --- | --- | --- |
| 1 · Account connections and Windows compilation | Testing | Native Settings and onboarding use the official CLIs. The real Codex account-status command reported ChatGPT sign-in. Claude Code reported signed out. All three Rust binaries cross-compiled for 64-bit Windows GNU. Subprocess fixtures exercised cancellation, expired sessions, limits and connection-test consent. | Run fresh installation, browser sign-in, DPAPI persistence and successful account inference on Windows. |
| 2 · Director and collaboration | In Development | Company persisted the exact katana prompt as a dependency plan. Loopback tests exercised role handoffs, bounded parallel work, resource locks, cross-review and scoped file delivery. A new server script can use an unambiguous existing Rojo service mapping. | Multiple signed-in providers must produce and review a complete multi-file feature in the same mission. |
| 3 · Studio and repair | Blocked | A subprocess MCP fixture exercised PC and mobile regressions, failed measurements, bounded repair, retest and rollback. The official Windows launcher and graphical Studio selection are implemented. Playtesting can save project-specific assertion profiles after checking the selected Studio schema and Edit state. | A running Studio with the official MCP connection and a disposable place is required to verify actual input, screenshots, device mode, game behavior, and Edit-mode recovery. |
| 4 · Memory, missions and recovery | In Development | Digest-bound standalone test receipts in Obsidian distinguish matching source from rolled-back or changed files. Edited receipts are excluded from retrieval. Project-scoped handoffs, owner-verified notes, file checkpoints, stale rollback refusal, and CPU/RAM-aware scheduling have local tests. The optional NVIDIA sampler reads utilization and VRAM from the driver. | Test driver metrics and crash recovery on the target laptop. Verified learning, contradictory knowledge detection and mission-wide rollback need further work. |
| 5 · Asset production, reuse and references | In Development | Real background Blender exported a rigged fixture-directed katana and animation. A packed-color test verified UV coordinates and texture pixels from both a Blender scene and its receipt-bound GLB. Local tests exercised procedural WAV/PNG production, asset digests, handoffs and reference import. | Verify the native textured viewport on Windows, upload/insertion and synchronized model, animations, VFX and SFX in the selected place. |
| 6 · Inspector, Discord and UI | In Development | The on-demand inspector compiles bounded Luau snapshots and flags specific source patterns for owner-directed review. Source hashes identify the inspected revision. | Measured Studio diagnostics, the existing DRZ Assistant bot integration, and native Windows UI validation remain open. The bot source and integration contract are absent from this checkout. |
| 7 · End-to-end and release | Blocked | Rojo 7.7.1 built a disposable Roblox place. Company accepted the full flame-katana prompt, selected departments and scoped a new server script. | Claude was signed out, Codex could not initialize its local state directory in the cloud sandbox, and Roblox Studio was unavailable. No complete katana or playtest receipt was delivered by this run. |

### Main-branch verification on 2026-12-03

The locked Rust desktop test run passed 48 tests. Python discovery passed 26 tests and the standalone SQLite workflow check passed. The native Linux development build and the Windows x64 GNU release cross-build succeeded. The basic HTTP and gateway smoke suites passed. The operations suite also passed with real Blender and Luau, including fixture-driven PC/mobile repair and retest. Windows execution, live provider inference and Studio gameplay remain open as detailed above.

The earlier v0.5 source-package snapshot below records what was available in its original packaging environment. The table above tracks current verification.

## Added in v0.5
- Eight native egui/eframe pages backed by local HTTP requests, off the UI thread. Real status, task prompts/results, approved workflow import, retry/pause/stop, file read/fingerprint/stage/apply/rollback, project inventory, memory search/logs, shared prompt skills, resource/request reporting and optional helpers. Simple local mascot animation based on active task state, zero model calls for movement. No Chromium. Visuals are a simplified native implementation, not pixel-identical to the design images.
- Draft workflow generation from a lead's response (explicit user review/import), one-owner dependency queue, recovery by requeueing a failed ID. Lead providers remain advisory; exact file replacements are owner-staged and approved, not autonomous multi-tool development.
- Sequential, bounded vision-guided PC/mobile input simulation: six profiles, distinct session runs, actual MCP capture/logs, choices restricted to owner-defined actions, shared daily request cap, Obsidian retrieval and result handoff, report approval. Requires a live, explicitly selected disposable Studio place, configured actual schemas and free vision route. AI age impressions are hypotheses. Device emulation is not physical touch testing. The user selects Studio device mode manually. Cannot handle arbitrary games/reflex play or full autonomous exploration.
- Blender installed binary discovery and background execution; safe declarative primitives/materials/object transform keyframes; sampled material-color mesh snapshot with orbit; FBX/GLB export and inspection. Not a full embedded Blender UI, texture render, rigging system, or real-time continuous preview. No automatic rigged Roblox animation conversion.
- Original procedural WAV (inherited Rust implementation) and local RGBA VFX ring/glow/streak PNGs; Lua aura template. No full VFX timeline/sound mixer or commercial generative SFX integration.
- Owner-approved Roblox Assets API multipart upload with type/size/creator/hash validation, zero expected price, receipt and bounded polling. Supports FBX/GLB/Studio-authored model and animation files, PNG/JPEG and audio. No automated insertion/wiring of model and animation IDs, or place publishing. Upload creates a permanent asset, and moderation/permissions still apply.
- Owner-configured MCP discovery and allowlisted calls including ForgeGUI when its compatible stdio server is available. Shared provider-independent prompt skills, not automatic native plugin installation or uniform support for all provider-specific tools.
- Windows build/test and launch scripts, locally generated bearer stored with DPAPI, separated default mock data. No secrets bundled. No automatic paid fallback; upstream billing settings must be verified by owner.

## Historical source-package tests
- `python tests/test_extensions.py`: 6 passed. Texture header/dimensions, profile restrictions, rejection of external image URL, mocked action/report sequence and cleanup, mocked failure cleanup, upload hash/preflight.
- `python tests/test_mcp.py`: 1 passed with a simulated stdio server.
- `python tests/workflow_sql.py`: 1 passed on SQLite fixture.
- `python -m compileall -q tools tests`: passed.
- ZIP integrity checked after packaging.

## Open gates at the original v0.5 snapshot
- Rust compilation, dependency compatibility, GUI behavior, HTTP end-to-end tests, Windows installer/launcher and DPAPI, actual resource benchmarks. CI is configured but not executed here.
- Real Claude/Codex/Gemini/FreeLLMAPI authentication and model responses; provider quota/billing and vision model availability. No claim of working live API connections.
- Actual Roblox/ForgeGUI MCP schemas and tests, physical mobile input, Blender generation/export/snapshot, upload/moderation, and user approval end-to-end.
- Full autonomous lead tool loop, enforced cross-provider capability sandbox, native provider skill/plugin sync, concurrent collaboration, rich agent office, chat streaming, image/video reference ingestion, graph visualization, textured live 3D, rig/animation editor, fully custom VFX and SFX editors, fully integrated in-game asset upload/assignment, process containment, GPU/CPU monitoring and installer distribution.

Use a disposable project, scoped vault, and owner-approved files. Emergency stop cancels backend work cooperatively and stops playtest decisions at the next checkpoint; external tools and remote API requests can still be in flight. Stop Studio manually if cleanup fails. Do not claim that proposed changes have been executed or that simulated evidence is real testing.
