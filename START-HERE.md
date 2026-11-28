# Ae Studio — Codex build kit

This folder is the latest v0.5 Easy Connect source plus the final product brief and design material. It is NOT an installer or a validated executable. You only need this kit; older NEXUS/Ae Studio archives are superseded for development.

## Start on Windows
1. Extract the entire ZIP into a normal writable folder, e.g. `Desktop\Ae Studio`. Keep an untouched copy of the ZIP.
2. Open Codex in the official ChatGPT desktop app (https://chatgpt.com/download/) or the official Codex CLI. Select the extracted folder as the local workspace; open the folder containing Cargo.toml, not the ZIP.
3. Paste `CODEX-START-PROMPT.md` into Codex. Allow ordinary build/test commands and dependency installation only after reviewing them. Do not give unrestricted computer access. Use a lower-cost model/reasoning level for routine changes if available.
4. Let Codex install/check development prerequisites (stable Rust, MSVC C++ build tools, Python) if needed, then compile and fix errors. These are developer-only requirements, not public end-user requirements.
5. Follow the build gates in AGENTS.md and FINAL-SPEC.md. First prove mock mode; then connect your own accounts and test on a disposable Roblox place and scoped vault. Never put keys in a prompt or repository. Revoke the previously exposed Groq key.
6. When the core is genuinely tested, Codex should produce a Windows x64 installer and portable package, then prepare a GitHub Actions Windows release workflow. No public publication until you approve the actual build and secret/license audit. GitHub Releases can host the installer; a website download button may point to the tested release later.

## File map
- CODEX-START-PROMPT.md — paste this one prompt to start.
- AGENTS.md — permanent repository instructions and implementation gates.
- FINAL-SPEC.md — full consolidated product requirements, including changes after v0.5.
- IMPLEMENTATION_STATUS.md — existing source limitations and prior test claims; not proof of live functionality.
- QUICKSTART.md / CONNECT-EASY.md / README.md — existing development setup and API documentation; older manual setup is interim.
- src/, Cargo.toml, tests/, tools/, config/, templates/ — current source, tests and integration helpers.
- knowledge/ — preinstalled shared Roblox skills and Obsidian starter notes/reference links (not model weights).
- design-references/ — prior UI concepts plus final visual reference set and animation inspiration. Concept images are not UI assets or evidence of functionality.

## Accounts (only when needed)
- Codex: official ChatGPT account authentication, if supported for the integration.
- Claude: official supported authentication appropriate to third-party software; API key if required.
- Gemini: https://aistudio.google.com/apikey
- Subagents: one supported key is enough to start (e.g. https://console.groq.com/keys); more keys optional; FreeLLMAPI also optional. Enter keys only in a trusted local secret store. Free quotas and vision support vary.
- Roblox Studio and Blender: your existing local installations. ForgeGUI optional with its own compatible MCP/account. Obsidian vault chosen locally.

No hosting needed to run the local application. No public installer has been built in this kit.
