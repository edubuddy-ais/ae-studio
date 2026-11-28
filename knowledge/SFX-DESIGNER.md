# SFX specialist and joint audiovisual planning

Agent sfx-designer (specialist) uses existing FreeLLMAPI credentials by default or AE_SFX_DESIGNER_ROUTE=ae for the existing free gateway. No new key, native CLI, external audio service or worker process. It retrieves scoped Obsidian memory and the existing SFX skills. It is advisory and cannot stage project file changes or publish.

## Coordinated workflow

POST /v1/audiovisual/plan with local owner bearer and {"brief":"Roblox lightning slash"} queues exactly four dependent model tasks:
1. VFX Designer drafts visuals and timing/questions.
2. SFX Designer receives that response and critiques/proposes aligned audio.
3. VFX Designer receives both responses and revises the timing.
4. SFX Designer receives all three handoffs and proposes a final structured recipe or needs_revision.

Existing workflow retrieval truncates each dependency to 2000 characters. Keep crucial timestamps and decisions early and concise. Each turn uses the existing daily request budget and single worker; failures block dependent turns. No autonomous endless chat. GET /v1/audiovisual/{workflow_id} returns the turn results, readiness flag and plan_hash. The flag only means the JSON recipe is valid, not that visual/audio quality or mutual agreement was objectively verified. Owner must read the discussion.

POST /v1/audiovisual/{workflow_id}/render with {"approved":true,"plan_hash":"<hash from status>"} validates the completed discussion and exact plan, then creates an original procedural layered WAV in generated-sfx. No AI calls for rendering. Bounded supported presets impact/slash/laser/ui/rumble; up to eight timestamped layers, 12 seconds total, mono PCM 22050 Hz, normalized headroom. No audio upload, image generation, Studio effects, real audio perception, or automatic Claude/Codex execution. The user can listen and approve later integration separately. Mock mode cannot render via this endpoint; existing generic SFX preview remains unchanged.

Frontend must use the dedicated endpoint for a guaranteed four-turn planning order, display each real turn and review/hash approval, then show the actual local WAV and handoff. Generic workflow planner only recommends the order, not a globally enforced dependency policy. No frontend edits or automatic live calls were performed here. Run cargo test --bin nexus-backend and full desktop smoke before release.
