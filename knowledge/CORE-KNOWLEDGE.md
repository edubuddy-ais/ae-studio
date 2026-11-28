# Ae Studio internal Roblox Core Knowledge v1.0.0

60 embedded skills in src/core_knowledge.rs; no UI route, no Obsidian writes, no network or model calls for retrieval. The existing backend context builder selects at most four matching skills by keyword/phrase relevance, with a small agent-role tie preference. The scope instruction is always included, even when no skill matches. Existing user-selected shared skills and vault notes remain separate. Runtime content is compiled in and not writable through the shared skill API. Local binaries/source can still be inspected or modified; hidden does not mean secret.

This is original operational guidance, not a trained model, complete API reference or validated gameplay implementation. Consult current official docs for exact APIs and supported asset formats:
- https://create.roblox.com/docs
- https://create.roblox.com/docs/scripting/security/client-server-boundary
- https://create.roblox.com/docs/scripting/events/remote
- https://create.roblox.com/docs/cloud-services/data-stores
- https://create.roblox.com/docs/performance-optimization
- https://create.roblox.com/docs/production/publishing/accessibility
- https://luau.org/
- https://docs.blender.org/manual/en/latest/

Integration: standard backend task context (including workflow retrieval) uses this module automatically. Dedicated external provider/tool paths must be audited separately. Scope is prompt-level only; robust Roblox-only enforcement requires independent task admission and tool capability checks, including direct external paths. Do not present it as a security boundary. No change to existing user skill API or Obsidian behavior. No new dependencies. Run cargo test --bin nexus-backend and existing full test suite; run real integration tests with authorized disposable projects before release. No runtime compilation was performed by the author of this commit.

## Catalog
- engine / studio-structure
- engine / studio-rojo
- engine / studio-mcp
- engine / studio-import
- engine / studio-publish
- engine / studio-world
- luau / luau-types
- luau / luau-architecture
- luau / luau-events
- luau / luau-scheduling
- luau / luau-state
- luau / luau-datastore
- luau / luau-testing
- luau / luau-debugging
- modeling / model-blockout
- modeling / model-topology
- modeling / model-uv
- modeling / model-materials
- modeling / model-rigging
- modeling / model-export
- animation / animation-r6
- animation / animation-r15
- animation / animation-locomotion
- animation / animation-combat
- animation / animation-creatures
- animation / animation-playback
- vfx / vfx-particles
- vfx / vfx-beams
- vfx / vfx-trails
- vfx / vfx-impact
- vfx / vfx-mesh
- vfx / vfx-budget
- sfx / sfx-design
- sfx / sfx-spatial
- sfx / sfx-mixing
- sfx / sfx-assets
- ui / ui-layout
- ui / ui-input
- ui / ui-accessibility
- ui / ui-motion
- ui / ui-data
- gameplay / game-combat
- gameplay / game-inventory
- gameplay / game-progression
- gameplay / game-npc
- gameplay / game-economy
- gameplay / game-rounds
- gameplay / game-physics
- security / network-remotes
- security / network-replication
- security / network-anticheat
- security / network-ownership
- security / security-credentials
- optimization / perf-profiling
- optimization / perf-streaming
- optimization / perf-memory
- optimization / perf-network
- testing / qa-playtest
- testing / qa-regression
- testing / qa-debug
