# Ae Studio v0.5 — implementation and validation ledger

**Source integration release, not a production-ready executable.** The packaging environment does not contain Rust, Windows, Roblox Studio or Blender. Rust downloads are blocked by DNS/network restrictions. No genuine provider credentials were used, no Roblox uploads were attempted, and no live games or vaults were modified. The native UI and Rust changes are not compiled or rendered here.

## Added in v0.5
- Eight native egui/eframe pages backed by local HTTP requests, off the UI thread. Real status, task prompts/results, approved workflow import, retry/pause/stop, file read/fingerprint/stage/apply/rollback, project inventory, memory search/logs, shared prompt skills, resource/request reporting and optional helpers. Simple local mascot animation based on active task state, zero model calls for movement. No Chromium. Visuals are a simplified native implementation, not pixel-identical to the design images.
- Draft workflow generation from a lead's response (explicit user review/import), one-owner dependency queue, recovery by requeueing a failed ID. Lead providers remain advisory; exact file replacements are owner-staged and approved, not autonomous multi-tool development.
- Sequential, bounded vision-guided PC/mobile input simulation: six profiles, distinct session runs, actual MCP capture/logs, choices restricted to owner-defined actions, shared daily request cap, Obsidian retrieval and result handoff, report approval. Requires a live, explicitly selected disposable Studio place, configured actual schemas and free vision route. AI age impressions are hypotheses. Device emulation is not physical touch testing. The user selects Studio device mode manually. Cannot handle arbitrary games/reflex play or full autonomous exploration.
- Blender installed binary discovery and background execution; safe declarative primitives/materials/object transform keyframes; sampled material-color mesh snapshot with orbit; FBX/GLB export and inspection. Not a full embedded Blender UI, texture render, rigging system, or real-time continuous preview. No automatic rigged Roblox animation conversion.
- Original procedural WAV (inherited Rust implementation) and local RGBA VFX ring/glow/streak PNGs; Lua aura template. No full VFX timeline/sound mixer or commercial generative SFX integration.
- Owner-approved Roblox Assets API multipart upload with type/size/creator/hash validation, zero expected price, receipt and bounded polling. Supports FBX/GLB/Studio-authored model and animation files, PNG/JPEG and audio. No automated insertion/wiring of model and animation IDs, or place publishing. Upload creates a permanent asset, and moderation/permissions still apply.
- Owner-configured MCP discovery and allowlisted calls including ForgeGUI when its compatible stdio server is available. Shared provider-independent prompt skills, not automatic native plugin installation or uniform support for all provider-specific tools.
- Windows build/test and launch scripts, locally generated bearer stored with DPAPI, separated default mock data. No secrets bundled; use a replacement Groq key. No automatic paid fallback; upstream billing settings must be verified by owner.

## Tests executed here
- `python tests/test_extensions.py`: 6 passed. Texture header/dimensions, profile restrictions, rejection of external image URL, mocked action/report sequence and cleanup, mocked failure cleanup, upload hash/preflight.
- `python tests/test_mcp.py`: 1 passed with a simulated stdio server.
- `python tests/workflow_sql.py`: 1 passed on SQLite fixture.
- `python -m compileall -q tools tests`: passed.
- ZIP integrity checked after packaging.

## Not verified / remaining before release
- Rust compilation, dependency compatibility, GUI behavior, HTTP end-to-end tests, Windows installer/launcher and DPAPI, actual resource benchmarks. CI is configured but not executed here.
- Real Claude/Codex/Gemini/Groq/FreeLLMAPI authentication and model responses; provider quota/billing and vision model availability. No claim of working live API connections.
- Actual Roblox/ForgeGUI MCP schemas and tests, physical mobile input, Blender generation/export/snapshot, upload/moderation, and user approval end-to-end.
- Full autonomous lead tool loop, enforced cross-provider capability sandbox, native provider skill/plugin sync, concurrent collaboration, rich agent office, chat streaming, image/video reference ingestion, graph visualization, textured live 3D, rig/animation editor, fully custom VFX and SFX editors, fully integrated in-game asset upload/assignment, process containment, GPU/CPU monitoring and installer distribution.

Use a disposable project, scoped vault, and owner-approved files. Emergency stop cancels backend work cooperatively and stops playtest decisions at the next checkpoint; external tools and remote API requests can still be in flight. Stop Studio manually if cleanup fails. Do not claim that proposed changes have been executed or that simulated evidence is real testing.
