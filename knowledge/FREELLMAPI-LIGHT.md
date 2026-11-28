# FreeLLMAPI light worker

An additional backend agent, freellmapi-light (role worker), separate from the three leads and six simulated playtesters. It uses the existing one-worker queue, core Roblox knowledge, scoped vault retrieval/handoff, request budget and cancellation. It is advisory and cannot serve as a completed lead for file proposals or tester followups.

Assign small Roblox-related text tasks (log triage, summaries, checklists, documentation, short snippet reviews). The workflow planner may recommend the worker when configured; an owner still reviews/imports plans. It does not execute Roblox or Blender tools, edit files, play games, or replace the leads. Escalation is a prompt-level instruction, not automatic rerouting or a semantic classifier.

Enable the existing local FreeLLMAPI gateway on a separate loopback port (default 31415). Set FREELLMAPI_API_KEY and NEXUS_FREELLMAPI_FREE_ONLY_CONFIRMED=1 only after verifying upstream routes are free and paid fallback is disabled. Optional NEXUS_FREELLMAPI_MODEL and NEXUS_FREELLMAPI_PORT select the existing routing profile and local port. Do not store keys in source or vault. This worker does not require changing NEXUS_REVIEWER_ROUTE and never directly falls back to a different provider. Free-tier billing is not independently verified.

Submit to POST /v1/tasks with the usual local bearer:
```json
{"agent":"freellmapi-light","prompt":"Summarize the supplied Roblox Studio error log and suggest a short reproduction checklist.","skills":[]}
```

The task prompt is limited to 8000 bytes, requested output to 768 tokens, response body to 1 MiB and returned content to 6000 characters. Mock mode calls no model. Existing FreeLLMAPI reviewers keep their 1800-token cap. Live provider setup, compile/tests and UI discovery still need verification. Codex should expose the worker using /v1/agents, not hardcode it as a tester or lead, and show availability from the existing /v1/providers endpoint. No frontend edits made here.
