//! Official account sessions. CLI output stays local and is reduced to fixed states.
use super::*;
use std::{collections::HashMap, process::Stdio};
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Accounts {
    views: HashMap<String, Value>,
    jobs: HashMap<String, Option<oneshot::Sender<()>>>,
}

fn executable(path: &FsPath) -> bool {
    path.is_absolute() && path.is_file() && {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .is_ok_and(|info| info.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
}

fn find(name: &str, extras: &[PathBuf]) -> Option<PathBuf> {
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .chain(extras.iter().cloned())
        .map(|dir| dir.join(&filename))
        .find(|path| executable(path))
}

struct Cli {
    path: PathBuf,
}

impl Cli {
    fn command(&self) -> Command {
        Command::new(&self.path)
    }
}

fn npm_codex(prefix: &FsPath) -> Option<PathBuf> {
    let (platform, target) = match env::consts::ARCH {
        "x86_64" => ("codex-win32-x64", "x86_64-pc-windows-msvc"),
        "aarch64" => ("codex-win32-arm64", "aarch64-pc-windows-msvc"),
        _ => return None,
    };
    let packages = prefix.join("node_modules/@openai");
    let codex = packages.join("codex");
    // Use the same native executable the official npm wrapper dispatches to.
    // A direct child can be cancelled without leaving the wrapper's child running.
    [
        packages.join(platform),
        codex.join("node_modules/@openai").join(platform),
        codex,
    ]
    .into_iter()
    .map(|package| package.join("vendor").join(target).join("bin/codex.exe"))
    .find(|path| executable(path))
}

fn directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for (var, subdirs) in [
        (
            "USERPROFILE",
            &[".local/bin", ".codex/bin", ".cargo/bin"][..],
        ),
        (
            "LOCALAPPDATA",
            &[
                "Microsoft/WinGet/Links",
                "Microsoft/WindowsApps",
                "Programs/Claude Code",
                "Programs/nodejs",
                "OpenAI/Codex/bin",
                "Programs/Codex/bin",
            ][..],
        ),
        ("APPDATA", &["npm"][..]),
        ("ProgramFiles", &["nodejs"][..]),
        ("HOME", &[".local/bin", ".codex/bin", ".cargo/bin"][..]),
    ] {
        if let Some(root) = env::var_os(var).map(PathBuf::from) {
            dirs.extend(subdirs.iter().map(|dir| root.join(dir)));
        }
    }
    dirs
}

fn resolve(agent: &str) -> Result<Option<Cli>, &'static str> {
    let var = if agent == "claude" {
        "NEXUS_CLAUDE_EXE"
    } else {
        "NEXUS_CODEX_EXE"
    };
    let dirs = directories();
    if let Some(value) = env::var_os(var) {
        let path = PathBuf::from(value);
        let path = if cfg!(windows)
            && agent == "codex"
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case("codex.cmd"))
        {
            path.parent().and_then(npm_codex)
        } else if executable(&path) {
            Some(path)
        } else if path.components().count() == 1 && path.file_name() == Some(path.as_os_str()) {
            path.to_str()
                .and_then(|name| find(name.trim_end_matches(env::consts::EXE_SUFFIX), &dirs))
        } else {
            None
        };
        return path
            .map(|path| Some(Cli { path }))
            .ok_or("The configured CLI executable path is invalid.");
    }
    if let Some(path) = find(agent, &dirs) {
        return Ok(Some(Cli { path }));
    }
    if cfg!(windows) && agent == "codex" {
        let path = env::var_os("PATH").unwrap_or_default();
        return Ok(env::split_paths(&path)
            .chain(dirs)
            .find_map(|directory| npm_codex(&directory))
            .map(|path| Cli { path }));
    }
    Ok(None)
}

pub fn command(agent: &str) -> Result<Command, String> {
    resolve(agent)
        .map_err(str::to_owned)?
        .map(|cli| cli.command())
        .ok_or("The official CLI is not installed.".into())
}

fn configure(command: &mut Command) {
    providers::clean_cli_env(command);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

async fn inspect(cli: &Cli, args: &[&str]) -> Result<(bool, String), &'static str> {
    use tokio::io::AsyncReadExt;
    let mut cmd = cli.command();
    configure(&mut cmd);
    let mut child = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "The official CLI could not start.")?;
    let mut out = child
        .stdout
        .take()
        .ok_or("CLI output is unavailable.")?
        .take(16_385);
    let mut err = child
        .stderr
        .take()
        .ok_or("CLI diagnostics are unavailable.")?
        .take(16_385);
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let success = tokio::time::timeout(Duration::from_secs(12), async {
        let (_, _, status) = tokio::try_join!(
            out.read_to_end(&mut stdout),
            err.read_to_end(&mut stderr),
            child.wait()
        )?;
        Ok::<_, std::io::Error>(status.success())
    })
    .await
    .map_err(|_| "The CLI did not respond in time.")?
    .map_err(|_| "The official CLI could not be checked.")?;
    if stdout.len() > 16384 || stderr.len() > 16384 {
        return Err("CLI diagnostics exceeded the size limit.");
    }
    if stdout.is_empty() {
        stdout = stderr;
    }
    Ok((success, String::from_utf8_lossy(&stdout).into_owned()))
}

fn session_state(agent: &str, success: bool, output: &str) -> &'static str {
    let diagnostic = output.to_ascii_lowercase();
    if !success
        && [
            "session expired",
            "authentication expired",
            "refresh_token_expired",
            "token has expired",
        ]
        .iter()
        .any(|message| diagnostic.contains(message))
    {
        return "authentication_expired";
    }
    if agent == "claude" {
        if let Ok(value) = serde_json::from_str::<Value>(output) {
            return match (
                success,
                value["loggedIn"].as_bool(),
                value["authMethod"].as_str(),
            ) {
                (true, Some(true), Some("claude.ai")) => "signed_in",
                (_, Some(false), _) | (true, Some(true), _) => "not_signed_in",
                _ => "connection_failed",
            };
        }
    } else {
        if success
            && output
                .lines()
                .any(|line| line.trim() == "Logged in using ChatGPT")
        {
            return "signed_in";
        }
        if output.lines().any(|line| {
            let line = line.trim();
            line == "Not logged in" || line.starts_with("Logged in using an API key")
        }) {
            return "not_signed_in";
        }
    }
    "connection_failed"
}

async fn session(cli: &Cli, agent: &str) -> Result<&'static str, &'static str> {
    let args = if agent == "claude" {
        ["auth", "status"]
    } else {
        ["login", "status"]
    };
    let (ok, output) = inspect(cli, &args).await?;
    Ok(session_state(agent, ok, &output))
}

pub async fn require_session(agent: &str) -> Result<(), String> {
    let cli = resolve(agent)
        .map_err(str::to_owned)?
        .ok_or("The official CLI is not installed.")?;
    match session(&cli, agent).await? {
        "signed_in" => Ok(()),
        "not_signed_in" => Err("Sign in with the account in Settings.".into()),
        "authentication_expired" => Err("CLI authentication expired.".into()),
        _ => Err("Could not verify the official account session.".into()),
    }
}

pub fn view(a: &App, agent: &str) -> Value {
    let Ok(accounts) = a.accounts.lock() else {
        return json!({"state":"connection_failed"});
    };
    let mut view = accounts
        .views
        .get(agent)
        .cloned()
        .unwrap_or_else(|| json!({"state": if a.mock { "unavailable" } else { "checking" }}));
    view["busy"] = json!(accounts.jobs.contains_key(agent));
    view
}

fn update(a: &App, agent: &str, state: &str, detail: &str) {
    if let Ok(mut accounts) = a.accounts.lock() {
        let view = accounts
            .views
            .entry(agent.into())
            .or_insert_with(|| json!({}));
        view["state"] = json!(state);
        view["detail"] = json!(detail);
    }
}

pub fn session_error(a: &App, agent: &str, error: &str) {
    let state = if error.contains("authentication expired") {
        "authentication_expired"
    } else if error.starts_with("Sign in") {
        "not_signed_in"
    } else {
        "connection_failed"
    };
    update(a, agent, state, error);
}

pub fn inference_result(a: &App, agent: &str, result: &Result<String, String>) {
    match result {
        Ok(_) => update(
            a,
            agent,
            "connected",
            "Inference succeeded with the selected model.",
        ),
        Err(error) if error.contains("usage limit") || error.contains("budget exhausted") => {
            update(a, agent, "usage_limit_reached", error)
        }
        Err(error) if error.contains("authentication expired") => update(
            a,
            agent,
            "authentication_expired",
            "The CLI reported an expired session. Sign in again.",
        ),
        Err(error) if error == "The CLI could not initialize its local state directory" =>
            update(a, agent, "connection_failed", "The CLI could not initialize its local state directory"),
        Err(_) => update(
            a,
            agent,
            "connection_failed",
            "Inference failed. Check the selected model and connection.",
        ),
    }
}

pub fn enabled(a: &App, agent: &str, value: bool) -> ResultApi<()> {
    a.db.lock().map_err(internal)?.execute(
        "INSERT INTO settings(name,value) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![format!("cli_{agent}_enabled"), if value { "1" } else { "0" }],
    ).map_err(internal)?;
    Ok(())
}

fn winget_install(package: &str, dirs: &[PathBuf]) -> Option<Command> {
    let mut command = Command::new(find("winget", dirs)?);
    command.args([
        "install",
        "--id",
        package,
        "--exact",
        "--source",
        "winget",
        "--accept-source-agreements",
        "--accept-package-agreements",
        "--disable-interactivity",
    ]);
    Some(command)
}

fn installer(agent: &str) -> Option<(Command, &'static str)> {
    if !cfg!(windows) {
        return None;
    }
    let dirs = directories();
    if agent == "claude" {
        return Some((
            winget_install("Anthropic.ClaudeCode", &dirs)?,
            "Install with WinGet",
        ));
    }
    let npm = find("node", &dirs).and_then(|node| {
        let script = node.parent()?.join("node_modules/npm/bin/npm-cli.js");
        script.is_file().then_some((node, script))
    });
    let Some((node, script)) = npm else {
        return Some((
            winget_install("OpenJS.NodeJS.LTS", &dirs)?,
            "Install Node.js",
        ));
    };
    let prefix = PathBuf::from(env::var_os("APPDATA")?).join("npm");
    if !prefix.is_absolute() {
        return None;
    }
    let mut command = Command::new(node);
    command
        .arg(script)
        .args(["install", "--global", "--prefix"])
        .arg(prefix)
        .args([
            "--registry",
            "https://registry.npmjs.org",
            "--no-audit",
            "--no-fund",
            "@openai/codex",
        ]);
    Some((command, "Install with npm"))
}

fn console(cmd: &mut Command) {
    providers::clean_cli_env(cmd);
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
}

async fn interactive(mut command: Command, max_seconds: u64) -> Result<(), &'static str> {
    console(&mut command);
    let success = tokio::time::timeout(Duration::from_secs(max_seconds), command.status())
        .await
        .map_err(|_| "The operation timed out.")?
        .map_err(|_| "Could not start the official operation.")?
        .success();
    if success {
        Ok(())
    } else {
        Err("The official command did not complete. Check the connection and try again.")
    }
}

async fn run(a: &App, agent: &str, action: &str) -> Result<(), &'static str> {
    if matches!(action, "install" | "install_node") {
        let (cmd, method) = installer(agent).ok_or(if agent == "claude" {
            "WinGet is unavailable. Install Windows App Installer or use official setup."
        } else {
            "Node.js and npm are required for this installation method. Use official setup to install them or use the standalone Codex installer."
        })?;
        if (method == "Install Node.js") != (action == "install_node") {
            return Err("The available installation method changed. Refresh and review it before continuing.");
        }
        update(
            a,
            agent,
            "installing",
            "Follow the official installer window for progress.",
        );
        interactive(cmd, 600).await?;
    }
    let Some(cli) = resolve(agent)? else {
        if let Ok(mut accounts) = a.accounts.lock() {
            accounts.views.insert(agent.into(), json!({
                "state":"not_installed",
                "install_method":installer(agent).map(|(_, name)| name),
                "detail": if cfg!(windows) && installer(agent).is_none() {
                    if agent == "claude" { "WinGet was not found." } else { "Node.js and npm were not found." }
                } else { "Install the official CLI to sign in." }
            }));
        }
        enabled(a, agent, false).map_err(|_| "Could not save connection settings.")?;
        return Ok(());
    };
    let (version_ok, version) = inspect(&cli, &["--version"]).await?;
    if !version_ok && action != "probe" {
        return Err("The CLI version check failed. Update the official CLI.");
    }
    let version = version
        .lines()
        .find(|line| {
            line.len() <= 90
                && line.split_whitespace().any(|word| {
                    word.as_bytes().first().is_some_and(u8::is_ascii_digit) && word.contains('.')
                })
                && line
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" .-_()".contains(&b))
        })
        .unwrap_or("Version unavailable");
    if let Ok(mut accounts) = a.accounts.lock() {
        let view = accounts
            .views
            .entry(agent.into())
            .or_insert_with(|| json!({}));
        view["path"] = json!(cli.path);
        view["version"] = json!(version);
        view["install_method"] = Value::Null;
    }

    if matches!(action, "login" | "device" | "switch" | "logout") {
        let _lease = NATIVE
            .acquire()
            .await
            .map_err(|_| "CLI scheduler closed.")?;
        if matches!(action, "switch" | "logout") {
            let mut command = cli.command();
            let args: &[&str] = if agent == "claude" {
                &["auth", "logout"]
            } else {
                &["logout"]
            };
            command.args(args);
            interactive(command, 30).await?;
            enabled(a, agent, false).map_err(|_| "Could not save connection settings.")?;
        }
        if action != "logout" {
            update(a, agent, "awaiting_authentication", "Finish sign-in in the browser. Follow any code instructions in the official CLI window.");
            let args: &[&str] = match (agent, action) {
                ("claude", _) => {
                    let (ok, help) = inspect(&cli, &["auth", "login", "--help"]).await?;
                    if !ok || !help.contains("--claudeai") {
                        return Err(
                            "Update Claude Code to a version that supports Claude account sign-in.",
                        );
                    }
                    &["auth", "login", "--claudeai"]
                }
                (_, "device") => {
                    let (ok, help) = inspect(&cli, &["login", "--help"]).await?;
                    if !ok || !help.contains("--device-auth") {
                        return Err("This Codex version does not support device-code sign-in.");
                    }
                    &["login", "--device-auth"]
                }
                _ => &["login"],
            };
            #[cfg(not(windows))]
            let mut cmd = {
                let terminal = find("x-terminal-emulator", &[]).ok_or(
                    "A system terminal is required for interactive sign-in on this platform.",
                )?;
                let mut command = Command::new(terminal);
                command.arg("-e").arg(&cli.path);
                command
            };
            #[cfg(windows)]
            let mut cmd = cli.command();
            cmd.args(args);
            interactive(cmd, 300).await?;
        }
    }
    if agent == "codex" && matches!(action, "probe" | "install") {
        let device_available = inspect(&cli, &["login", "--help"])
            .await
            .is_ok_and(|(ok, help)| ok && help.contains("--device-auth"));
        if let Ok(mut accounts) = a.accounts.lock() {
            accounts
                .views
                .entry(agent.into())
                .or_insert_with(|| json!({}))["device_auth"] = json!(device_available);
        }
    }
    let state = session(&cli, agent).await?;
    if state != "signed_in" {
        enabled(a, agent, false).map_err(|_| "Could not save connection settings.")?;
        update(
            a,
            agent,
            state,
            if state == "not_signed_in" {
                "Sign in with your account to use this provider in My Team."
            } else if state == "authentication_expired" {
                "The CLI session has expired. Sign in again."
            } else {
                "The installed CLI did not confirm a supported account session."
            },
        );
        return Ok(());
    }
    enabled(a, agent, true).map_err(|_| "Could not save connection settings.")?;
    if action == "test" {
        update(
            a,
            agent,
            "testing_connection",
            "Checking inference with the selected model.",
        );
        let result = native_text(
            a,
            agent,
            "Reply with DRZ_CONNECTION_OK only. Do not use tools.".into(),
        )
        .await
        .and_then(|response| {
            if response.trim() == "DRZ_CONNECTION_OK" {
                Ok(response)
            } else {
                Err("The CLI returned an unexpected connection-test response.".into())
            }
        });
        inference_result(a, agent, &result);
    } else {
        update(
            a,
            agent,
            "signed_in",
            "Account verified by the CLI. Test the connection to verify inference.",
        );
    }
    Ok(())
}

fn start(a: &App, agent: &str, action: &str) -> Result<(), &'static str> {
    let (tx, rx) = oneshot::channel();
    {
        let mut accounts = a
            .accounts
            .lock()
            .map_err(|_| "Connection status is unavailable.")?;
        if accounts.jobs.contains_key(agent) {
            return Err("This account already has an operation in progress.");
        }
        accounts.jobs.insert(agent.into(), Some(tx));
    }
    if action == "test" {
        update(
            a,
            agent,
            "testing_connection",
            "Checking the official session before inference.",
        );
    }
    let (a, agent, action) = (a.clone(), agent.to_owned(), action.to_owned());
    tokio::spawn(async move {
        let finished = tokio::select! {
            result = run(&a, &agent, &action) => Some(result),
            _ = rx => None,
        };
        match finished {
            Some(Err(error)) => update(&a, &agent, "connection_failed", error),
            None => {
                let _ = run(&a, &agent, "probe").await;
                if let Ok(mut accounts) = a.accounts.lock() {
                    accounts
                        .views
                        .entry(agent.clone())
                        .or_insert_with(|| json!({}))["detail"] =
                        json!("Operation cancelled. Refresh to check the current CLI session.");
                }
            }
            _ => {}
        }
        if let Ok(mut accounts) = a.accounts.lock() {
            accounts.jobs.remove(&agent);
        }
    });
    Ok(())
}

pub fn discover(a: &App) {
    if !a.mock {
        for agent in ["claude", "codex"] {
            let _ = start(a, agent, "probe");
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountAction {
    action: String,
    #[serde(default)]
    confirmed: bool,
}

pub async fn action(
    State(a): State<App>,
    h: HeaderMap,
    Path(agent): Path<String>,
    Json(input): Json<AccountAction>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if a.mock || !matches!(agent.as_str(), "claude" | "codex") {
        return Err(bad("Choose a provider in a live workspace."));
    }
    if input.action == "cancel" {
        let mut accounts = a.accounts.lock().map_err(internal)?;
        let sender = accounts
            .jobs
            .get_mut(&agent)
            .and_then(Option::take)
            .ok_or_else(|| bad("No account operation is active."))?;
        let _ = sender.send(());
    } else {
        if !matches!(
            input.action.as_str(),
            "probe"
                | "login"
                | "logout"
                | "switch"
                | "device"
                | "test"
                | "install"
                | "install_node"
        ) || (matches!(input.action.as_str(), "device" | "install_node") && agent != "codex")
        {
            return Err(bad("Unsupported account action."));
        }
        if matches!(
            input.action.as_str(),
            "test" | "install" | "install_node" | "logout" | "switch"
        ) && !input.confirmed
        {
            return Err(bad("Confirm this account action first."));
        }
        start(&a, &agent, &input.action).map_err(bad)?;
    }
    Ok(Json(json!({"started":true})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_official_account_sessions_are_eligible() {
        assert_eq!(
            session_state("codex", true, "Logged in using ChatGPT\n"),
            "signed_in"
        );
        assert_eq!(
            session_state("codex", false, "Not logged in"),
            "not_signed_in"
        );
        assert_eq!(
            session_state("codex", true, "Logged in using an API key - secret"),
            "not_signed_in"
        );
        assert_eq!(session_state("codex", true, ""), "connection_failed");
        assert_eq!(
            session_state(
                "claude",
                true,
                r#"{"loggedIn":true,"authMethod":"claude.ai"}"#
            ),
            "signed_in"
        );
        assert_eq!(
            session_state(
                "claude",
                true,
                r#"{"loggedIn":true,"authMethod":"api_key"}"#
            ),
            "not_signed_in"
        );
        assert_eq!(
            session_state("claude", false, r#"{"loggedIn":false}"#),
            "not_signed_in"
        );
        assert_eq!(
            session_state("claude", false, "Network unavailable"),
            "connection_failed"
        );
    }
}
