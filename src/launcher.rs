#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod secrets;
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Workspace {
    project: Option<PathBuf>,
    vault: Option<PathBuf>,
}

struct Backend(Child);

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn copy_seed(source: &Path, target: &Path) -> io::Result<()> {
    if target.exists() {
        return Ok(());
    }
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let out = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_seed(&entry.path(), &out)?;
        } else if entry.file_type()?.is_file() {
            fs::copy(entry.path(), out)?;
        }
    }
    Ok(())
}

fn data_root() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("AE_LAUNCHER_DATA") {
        return Ok(path.into());
    }
    #[cfg(windows)]
    let root = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let root = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    root.map(|p| p.join("Ae Studio"))
        .ok_or_else(|| io::Error::other("User data directory unavailable"))
}

fn exe(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}

#[cfg(windows)]
fn installer_guard() -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    // Keep this name in sync with AppMutex in packaging/windows.iss.
    // The installer checks for the object. Launchers share it without locking it.
    let name: Vec<u16> = "DRZCollectiveRunning\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn launch() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    let _installer_guard = installer_guard()?;

    let args: Vec<_> = env::args().skip(1).collect();
    if args.iter().any(|arg| arg != "--mock" && arg != "--check") {
        return Err("AeStudio supports --mock and --check".into());
    }
    let mock = args.contains(&"--mock".to_string());
    let check = args.contains(&"--check".to_string());
    let own = env::current_exe()?;
    let bundle = own.parent().ok_or("Application directory unavailable")?;
    let base = data_root()?.join(if mock { "Mock" } else { "Workspace" });
    fs::create_dir_all(&base)?;
    let profile = base.join("workspace.json");
    let cfg: Workspace = if profile.is_file() {
        serde_json::from_slice(&fs::read(&profile)?)?
    } else {
        Workspace::default()
    };
    let project = if !mock && cfg.project.is_some() {
        cfg.project.unwrap().canonicalize()?
    } else {
        let default = base.join("Project");
        fs::create_dir_all(&default)?;
        default.canonicalize()?
    };
    let vault = if !mock && cfg.vault.is_some() {
        cfg.vault.unwrap().canonicalize()?
    } else {
        let default = base.join("Vault");
        copy_seed(&bundle.join("knowledge/vault"), &default)?;
        default.canonicalize()?
    };
    if !project.is_dir() || !vault.is_dir() || project == vault {
        return Err("Choose separate project and Obsidian vault directories".into());
    }

    let identity = Sha256::digest(serde_json::to_vec(&(&project, &vault))?);
    let data = base.join("Projects").join(hex::encode(&identity[..16]));
    fs::create_dir_all(&data)?;
    let launcher_lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(data.join("launcher.lock"))?;
    launcher_lock
        .try_lock()
        .map_err(|_| "DRZ Collective is already open for this project")?;
    let knowledge = data.join("Knowledge");
    copy_seed(&bundle.join("knowledge"), &knowledge)?;
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    let command = |name: &str| {
        let mut cmd = Command::new(exe(bundle, name));
        cmd.current_dir(bundle)
            .env("NEXUS_MOCK", if mock { "1" } else { "0" })
            .env("NEXUS_DATA", &data)
            .env("DRZ_APPEARANCE_FILE", base.join("appearance"))
            .env("NEXUS_VAULT", &vault)
            .env("AE_WORKSPACE_PROFILE", &profile)
            .env("NEXUS_PROJECT", &project)
            .env("NEXUS_KNOWLEDGE", &knowledge)
            .env("NEXUS_PORT", port.to_string())
            .env("AE_MCP_CONFIG", base.join("mcp.json"))
            .env("AE_REUSABLE_ROOT", base.join("Reusable"))
            .stdin(Stdio::null());
        let python = exe(&bundle.join("runtime"), "python");
        if python.is_file() {
            cmd.env("AE_PYTHON_EXE", python);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    };

    let create_key = || -> Result<String, Box<dyn std::error::Error>> {
        let result = command("nexus-backend")
            .args(["key-create", "installed-desktop"])
            .output()?;
        if !result.status.success() {
            return Err("Cannot create local application access key".into());
        }
        let stdout = String::from_utf8(result.stdout)?;
        let key = stdout.lines().last().ok_or("Local key is missing")?;
        if key.len() != 73 || !key.starts_with("nx_local_") {
            return Err("Invalid local application access key".into());
        }
        Ok(key.into())
    };
    #[cfg(windows)]
    let key = {
        let path = data.join("launcher-key.dpapi");
        if path.is_file() {
            String::from_utf8(secrets::unprotect(&fs::read(path)?)?)?
        } else {
            let key = create_key()?;
            fs::write(path, secrets::protect(key.as_bytes())?)?;
            key
        }
    };
    #[cfg(not(windows))]
    let key = create_key()?;

    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    #[cfg(windows)]
    let job = ProcessJob::new()?;
    let mut server = Backend(
        command("nexus-backend")
            .arg("serve")
            .env_remove("AE_LOCAL_API_KEY")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    #[cfg(windows)]
    job.add(&server.0)?;
    let base_url = format!("http://127.0.0.1:{port}");
    let mut ready = false;
    for _ in 0..60 {
        if server.0.try_wait()?.is_some() {
            return Err("The local backend exited during startup".into());
        }
        if let Ok(response) = client
            .get(format!("{base_url}/v1/project"))
            .bearer_auth(&key)
            .send()
        {
            if response.status().is_success()
                && response
                    .json::<serde_json::Value>()?
                    .get("mock")
                    .and_then(|v| v.as_bool())
                    == Some(mock)
            {
                ready = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !ready {
        return Err("The local backend did not confirm readiness".into());
    }
    if !check {
        let mut ui = command("ae-studio").env("AE_LOCAL_API_KEY", &key).spawn()?;
        #[cfg(windows)]
        if let Err(error) = job.add(&ui) {
            let _ = ui.kill();
            let _ = ui.wait();
            return Err(error.into());
        }
        let status = ui.wait();
        let _ = client
            .post(format!("{base_url}/v1/emergency-stop"))
            .bearer_auth(&key)
            .json(&serde_json::json!({}))
            .send();
        if !status?.success() {
            return Err("DRZ Collective closed unexpectedly".into());
        }
    }
    Ok(())
}

#[cfg(windows)]
struct ProcessJob(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl ProcessJob {
    fn new() -> io::Result<Self> {
        use windows_sys::Win32::System::JobObjects::*;
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            );
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }
    }

    fn add(&self, child: &Child) -> io::Result<()> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        if unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for ProcessJob {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn main() {
    if let Err(error) = launch() {
        #[cfg(windows)]
        if !env::args().any(|a| a == "--check") {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
            let title: Vec<_> = "DRZ Collective\0".encode_utf16().collect();
            let text: Vec<_> = format!("{}\0", error).encode_utf16().collect();
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    text.as_ptr(),
                    title.as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        eprintln!("DRZ Collective startup failed: {error}");
        std::process::exit(1);
    }
}
