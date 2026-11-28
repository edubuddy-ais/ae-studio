# Ae Studio development progress

## Verified checkpoint

The repository began with a README. The supplied v0.5 kit supplied the native Rust desktop, backend, Python helpers, tests, and Roblox Mastery knowledge pack. The original kit remains available as a rollback baseline. The concept images, mascot references, and video were reviewed locally. Reference media stays with the original kit pending a rights review.

- The desktop and backend build from `Cargo.lock`. The mock launcher uses its own project, vault, and editable knowledge copy. The backend binds its SQLite directory to a project, vault, and execution mode, and refuses a concurrent backend using that directory.
- A task now uses the same vault retrieval for its context and event log. Handoffs are written as complete Markdown files before completion, and finalization respects a cancellation recorded before the task finishes.
- The native shell has a monochrome gradient and a persistent session indicator. The network and helper threads wake the UI when they have results. Minimized windows suspend scheduled refresh and mascot animation.
- HTTP tests verify bearer authorization, mock isolation, vault handoffs, workflow dependencies, queued cancellation and retry, stale file approvals, owner apply and rollback, restart, and WAV generation. The loopback gateway fixture uses temporary data and vault paths.
- The Windows/Linux CI definition uses locked dependencies, runs both HTTP fixtures, and collects the two tested Windows executables as a CI artifact.

## Validation

- Linux x64, Rust 1.100.1. Release build of both binaries passed. Six Rust tests, eight Python fixture tests, and both HTTP smoke tests passed.
- In the native Linux desktop window, all eight navigation pages opened. A task submitted from Overview was processed by the local backend and reached completed state in SQLite with a mock result.
- Blender 4.3.2 ran in the background. The sample generated a `.blend` file, inspection data, a preview with 84 material-colored triangles, and GLB and FBX files with valid headers.
- The known credential-pattern scan did not flag tracked project content. The kit says to revoke the previously exposed Groq key before configuring a replacement.

## Roadmap and release gates

1. Verify Windows x64 CI and the desktop launcher on Windows. Test DPAPI behavior, process containment, and shutdown during external work.
2. Complete connection onboarding and configurable agent profiles. Verify real provider authentication and model discovery, add secure multi-key storage and enforce confirmed free reviewer routes. Exercise cancellation and quotas with controlled requests.
3. Extend task ownership and file locking, replay-safe approvals, and project-scoped vault indexing and verification. Verify recovery across process restarts.
4. Verify live Roblox Studio and ForgeGUI MCP schemas, scoped tool permissions, and six evidence-based PC/mobile playtests in a disposable place. Validate rigging, textured previews and exports in Studio. Uploads require separate owner approval.
5. Continue the eight-page design work, integrate the original mascot artwork where rights allow, and finish the asset editors. Measure CPU, RAM, and VRAM on the target Windows laptop with Roblox Studio, Discord, and Chrome open.
6. Package and test the portable build and `AeStudio-Setup.exe` on clean Windows. Check first launch, updates, crash recovery, and uninstall. Publish only after the release gates are verified and the owner approves.

Live provider calls, Obsidian application integration, Roblox Studio, real device behavior, Windows installation, and public release remain unverified. The mock workflow uses local Markdown files and does not require an Obsidian process.
