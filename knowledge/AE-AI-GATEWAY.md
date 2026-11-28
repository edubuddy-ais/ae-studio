# Ae AI Gateway (optional, local)

The existing loopback Rust server is the gateway. No extra hosting, dependencies, or shared provider credentials. It reuses existing owner bearer authentication, SQLite queue, daily attempt budget, task cancellation, project-scoped Obsidian retrieval/handoff, core Roblox knowledge and reviewer approval state. Existing reviewer routes remain unchanged unless the owner explicitly selects ae. Existing Claude/Codex/Gemini lead connections and external screenshot playtests are not replaced.

## Configure in the local live backend environment

- NEXUS_REVIEWER_ROUTE=ae
- GROQ_API_KEY and NEXUS_GROQ_FREE_ONLY_CONFIRMED=1 (only after verifying account is free and paid usage is disabled). Optional NEXUS_GROQ_MODEL; existing default openai/gpt-oss-120b.
- OPENROUTER_API_KEY and AE_OPENROUTER_FREE_ONLY_CONFIRMED=1 (only after verifying no paid/BYOK routes). The model is fixed to openrouter/free and zero price ceilings are requested.
- GEMINI_API_KEY, NEXUS_GEMINI_MODEL and AE_GEMINI_FREE_ONLY_CONFIRMED=1 (only for a free-tier model in a non-billed project).
- Set at least one eligible provider. Do not put keys in source, notes or screenshots. Restart after changing environment. Existing Windows launcher/config may need to be updated to pass these values without overriding NEXUS_REVIEWER_ROUTE.

The route tries configured Groq, OpenRouter, then Gemini. It falls back on HTTP 429/503 only, skipping that route for 60 seconds. It stops on auth/payment/other errors or uncertain delivery; every upstream attempt counts against the existing daily budget. Never automatically choose a paid model. Free-account confirmation is not independent billing verification. OpenRouter free router selects its free upstream model; other provider model IDs are configured locally. Provider availability and terms can change.

## API

Base URL: http://127.0.0.1:47831/v1 (or configured NEXUS_PORT).
Use the existing Ae Studio owner bearer (nx_local_...), or generate a revocable key with nexus-backend.exe key-create ae-gateway against the same NEXUS_DATA directory. This is a full owner-level local credential, NOT a restricted public token; never distribute it or expose the port. No provider credentials are accepted in requests.

GET /v1/models lists ae-roblox when live and enabled.
GET /v1/ai-gateway/status reports configured/cooling flags, not verified billing or model availability.
POST /v1/chat/completions accepts the text-only non-streaming OpenAI-style subset:
```json
{"model":"ae-roblox","messages":[{"role":"user","content":"Suggest a secure Roblox inventory system in Luau."}],"stream":false}
```
Optional max_tokens or max_completion_tokens must equal 1800 (fixed upstream output cap). Unknown fields, arbitrary models, system messages, tools, multimodal input and streaming are rejected. No fabricated token counts/finish reason; the result contains the actual task ID and reported route. The HTTP endpoint queues an existing adult PC reviewer (advisory chat, not an actual playtest), uses the existing one-worker scheduler, writes the normal handoff and marks the result awaiting approval. Timeout after 120 seconds requests cancellation; already transmitted upstream work can still consume quota. Requests are local trusted-owner only, can read relevant configured vault excerpts and send them to the chosen provider, and should never be exposed publicly. Scope admission checks explicit Roblox/Luau context plus system instructions, not a semantic security boundary; this endpoint has no tool execution.

## Verification

Run cargo test --bin nexus-backend and full desktop tests; exercise mock rejection, unauthorized access, free-confirmation missing, pause/stop, concurrent requests, provider 429/503, 401/402 no fallback, timeout and task handoff. Test live with disposable project and approved free accounts. Source added and inspected; no live calls or compilation performed by the author. UI configuration, automatic discovery of provider models, vision, scoped gateway-only keys, streaming and generic SDK compatibility are follow-up work. Do not claim they are implemented.

Provider references:
- https://console.groq.com/docs/openai
- https://openrouter.ai/openrouter/free
- https://openrouter.ai/docs
- https://ai.google.dev/gemini-api/docs/pricing
