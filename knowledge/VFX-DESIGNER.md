# Ae Studio VFX design specialist

Agent ID: vfx-designer. Role: specialist (not a lead, tester or general-purpose assistant). Owns Roblox VFX visual direction: flame auras, energy beams, elemental effects, hit impacts, magic circles, slash trails, readable combat timing, color palettes, original texture briefs and performance-conscious effect recipes. The core skill selector always includes the VFX performance baseline plus up to three relevant skills. The normal task queue reads project memory and writes handoffs; no new worker process is introduced.

Default route: FreeLLMAPI (uses existing local gateway credentials and explicit free-only confirmation). Optional AE_VFX_DESIGNER_ROUTE=ae uses the existing Ae AI Gateway configured free routes. No paid fallback or new keys are introduced. Requested output cap 1800 tokens. This is a text design specialist: it does not generate actual images, render previews, inspect screenshots, modify Studio or publish assets. Claude owns effect implementation; Codex owns script integration; the reviewer tests actual evidence. Planner instructions propose this dependency order; owner approval is still required to import workflows. It cannot stage file proposals or act as a lead for tester followups because existing permissions require role=lead.

Example POST /v1/tasks with existing local bearer:
```json
{"agent":"vfx-designer","prompt":"Design a stylized Roblox crimson flame aura for an R6 combat arm. Include layer settings, impact timing, mobile budget and implementation handoff.","skills":[]}
```

UI follow-up: discover roster via /v1/agents and treat specialist separately. Do not hardcode it as lead/tester or claim live visual generation. No frontend modifications in this commit. Compile cargo test --bin nexus-backend, run desktop tests and smoke, verify mock and live free-only tasks with disposable project. Source-level tests added; live calls and Rust compilation not performed here.
