# DRZ Assistant account setup

Use **Settings → Connected accounts** in a live DRZ Collective workspace. Select **Sign in with Claude** for Claude Code or **Sign in with ChatGPT** for Codex. Existing CLI account sessions are detected on startup. The CLI manages browser sign-in and its own credentials. Never ask for a password, API key, token, or authorization code in DRZ Assistant. If Claude asks for a code, enter it only in the official CLI window. Codex can offer **Use device code** when its version supports that flow.

On Windows, DRZ offers WinGet for Claude Code and npm for the official Codex CLI. If Node.js and npm are missing, DRZ can offer Node.js LTS via WinGet as a separate installation. The user must confirm each package. Check the installation row for the path and version. If DRZ reports a bad configured path, correct or clear the executable override and refresh discovery.

**Signed in** means the official CLI verified the account. **Connected** means inference succeeded. **Test connection** requires confirmation and spends one small inference attempt. If the connection fails while signed in, check network access, selected model access, local usage caps, and the provider's service status. **Usage limit reached** may reflect a local cap or a provider limit. Wait for the applicable reset or revise the owner's local cap as appropriate. DRZ uses the account route and does not fall back to API billing.

Use **Refresh** after changing the CLI account outside the app. **Switch account** logs out the prior account before opening login. **Sign out** affects the official CLI outside DRZ Collective too. To route a custom employee, choose the CLI provider and an optional supported model under **My Team**. A blank model uses the saved provider default.

Official setup links

- https://code.claude.com/docs/en/setup
- https://developers.openai.com/codex/cli

## Company and Studio troubleshooting

A successful CLI status check enables an account in My Team. If the Director reports that the CLI cannot initialize its local state directory, check that the official CLI can run normally under the current OS user, then refresh the account. DRZ uses the CLI's own credentials. An unavailable provider, failed test, or blocked Studio connection stays visible in the mission.

Use Projects → Connect Studio to find open instances and select the disposable project window. Enable MCP in Studio first. The automatic Windows connection supports scoped inspection. Playtest evidence → Automatic Company regression saves a PC or mobile startup assertion profile after checking the selected Studio's schema and Edit mode. A successful playtest needs fresh console assertions and a captured frame. Keep device and gameplay markers distinct. A Rojo build or a standalone compiler check provides local evidence only.

## Blender preview support

The native model viewport uses sampled geometry and UV coordinates from the background Blender process. For a textured preview, pack the base-color image in the blend file, use the active UV layer, and connect an Image Texture directly to Principled Base Color. Receipt-bound GLBs can include embedded PNG textures. Unsupported material graphs use the material-color preview.
