use super::*;
use crate::local_imports::{self, Receipt};
use std::{
    io::Cursor,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub(super) struct Playback(std::process::Child);
impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn play_audio(path: &std::path::Path, format: &str) -> std::io::Result<Playback> {
    use std::process::Stdio;
    let mut command = std::process::Command::new("ffplay");
    command.env_clear();
    for key in [
        "PATH",
        "SystemRoot",
        "WINDIR",
        "XDG_RUNTIME_DIR",
        "PULSE_SERVER",
        "WAYLAND_DISPLAY",
        "DISPLAY",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    command
        .args([
            "-v",
            "error",
            "-nodisp",
            "-autoexit",
            "-t",
            "60",
            "-max_alloc",
            "33554432",
            "-protocol_whitelist",
            "file",
            "-f",
            format,
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(Playback)
}

pub(super) struct Job {
    pub cancel: Arc<AtomicBool>,
    pub events: mpsc::Receiver<Event>,
}

pub(super) enum Event {
    File(Result<(Receipt, String), String>),
    Finished,
}

pub(super) enum Source {
    Paths(Vec<PathBuf>),
    Picker { folder: bool },
    Clipboard,
    Saved(Receipt),
}

impl Studio {
    pub(super) fn start_import(&mut self, source: Source) {
        if self.pending != 0 {
            self.notice = "Wait for the current request before changing attachments".into();
            return;
        }
        if self.chat.import_job.is_some() {
            self.notice = "An import is already running".into();
            return;
        }
        let limit = local_imports::attachment_limit();
        let left = limit.saturating_sub(
            self.chat.local_files.len() + self.chat.references.len() + self.chat.artifacts.len(),
        );
        if left == 0 {
            self.notice = format!("This message already has {limit} attachments");
            return;
        }
        let data = PathBuf::from(txt(&self.data("project"), "data"));
        if !data.is_absolute() {
            self.notice = "Connect the project workspace before importing files".into();
            return;
        }
        let (send, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.chat.import_job = Some(Job {
            cancel: cancel.clone(),
            events,
        });
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let emit = |result: std::io::Result<Receipt>| {
                let loaded = result.and_then(|receipt| {
                    let path = data
                        .join("local-imports")
                        .join(&receipt.id)
                        .join(&receipt.name);
                    let summary = local_imports::inspect(&path, &receipt.name)?;
                    Ok((receipt, summary))
                });
                let _ = send.send(Event::File(loaded.map_err(|error| error.to_string())));
                ctx.request_repaint();
            };
            let copy = |paths: Vec<PathBuf>| {
                if paths.len() > left {
                    emit(Err(std::io::Error::other(format!(
                        "Choose up to {left} more attachments"
                    ))));
                    return;
                }
                for path in paths {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let result = (|| {
                        let meta = std::fs::symlink_metadata(&path)?;
                        if meta.is_dir() {
                            return local_imports::stage_folder(&data, &path, &cancel);
                        }
                        if !meta.is_file() {
                            return Err(std::io::Error::other(
                                "Choose regular files or Obsidian folders",
                            ));
                        }
                        let name = path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .ok_or_else(|| std::io::Error::other("File name must be Unicode"))?;
                        local_imports::stage(&data, name, std::fs::File::open(&path)?, &cancel)
                    })();
                    emit(result);
                }
            };
            match source {
                Source::Paths(paths) => copy(paths),
                Source::Saved(receipt) => {
                    emit(local_imports::resolve(&data, &receipt).map(|_| receipt))
                }
                Source::Clipboard => emit((|| {
                    let mut clipboard = arboard::Clipboard::new().map_err(std::io::Error::other)?;
                    let image = clipboard.get_image().map_err(std::io::Error::other)?;
                    if image.width.saturating_mul(image.height) > 16_777_216 {
                        return Err(std::io::Error::other(
                            "Clipboard image exceeds the pixel limit",
                        ));
                    }
                    let mut png = Vec::new();
                    use image::ImageEncoder;
                    image::codecs::png::PngEncoder::new(&mut png)
                        .write_image(
                            &image.bytes,
                            image.width as u32,
                            image.height as u32,
                            image::ExtendedColorType::Rgba8,
                        )
                        .map_err(std::io::Error::other)?;
                    local_imports::stage(&data, "Clipboard.png", Cursor::new(png), &cancel)
                })()),
                Source::Picker { folder } => {
                    #[cfg(windows)]
                    {
                        let picker = rfd::FileDialog::new();
                        if folder {
                            if let Some(path) = picker.pick_folder() {
                                emit(local_imports::stage_folder(&data, &path, &cancel));
                            }
                        } else if let Some(paths) = picker.pick_files() {
                            copy(paths);
                        }
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = folder;
                        emit(Err(std::io::Error::other("Native selection is available on Windows. Drop files onto the composer.")));
                    }
                }
            }
            let _ = send.send(Event::Finished);
            ctx.request_repaint();
        });
    }

    pub(super) fn collect_imports(&mut self) {
        let Some(job) = self.chat.import_job.as_ref() else {
            return;
        };
        while let Ok(event) = job.events.try_recv() {
            match event {
                Event::File(Ok((receipt, summary))) => {
                    if !self
                        .chat
                        .local_files
                        .iter()
                        .any(|item| item.digest == receipt.digest)
                    {
                        self.chat
                            .import_previews
                            .insert(receipt.id.clone(), summary);
                        self.chat.local_files.push(receipt);
                        self.chat.share_imports = false;
                    } else {
                        self.notice = "That file is already attached".into();
                    }
                }
                Event::File(Err(error)) => self.notice = error,
                Event::Finished => {
                    self.chat.import_job = None;
                    break;
                }
            }
        }
    }

    pub(super) fn clear_local_imports(&mut self) {
        if let Some(job) = self.chat.import_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.chat.local_files.clear();
        self.chat.import_previews.clear();
        self.chat.import_audio = None;
        self.chat.share_imports = false;
    }

    pub(super) fn import_chips(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.chat.import_job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Importing local files");
                if ui.small_button("Cancel").clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            });
        }
        let data = PathBuf::from(txt(&self.data("project"), "data")).join("local-imports");
        let mut remove = None;
        let mut save = None;
        let mut listen = None;
        if let Some(playback) = self.chat.import_audio.as_mut() {
            if playback.0.try_wait().ok().flatten().is_some()
                || ui.small_button("Stop audio preview").clicked()
            {
                self.chat.import_audio = None;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (index, item) in self.chat.local_files.iter().enumerate() {
                let relative = format!("{}/{}", item.id, item.name);
                let kind = local_imports::ext(&item.name);
                if matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
                    if let Some(texture) = self.gallery.image(&data, &relative) {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(Vec2::splat(32.)));
                    }
                }
                let response = ui.menu_button(&item.name, |ui| {
                    ui.label(format!("{} bytes · Local staging", item.bytes));
                    if let Some(summary) = self.chat.import_previews.get(&item.id) {
                        egui::ScrollArea::vertical()
                            .max_height(160.)
                            .show(ui, |ui| {
                                ui.set_max_width(340.);
                                ui.label(summary);
                            });
                    }
                    if matches!(kind.as_str(), "wav" | "mp3" | "ogg")
                        && ui.button("Play audio preview").clicked()
                    {
                        listen = Some((data.join(&relative), kind.clone()));
                        ui.close_menu();
                    }
                    if ui.button("Save to project").clicked() {
                        save = Some((index, "project"));
                        ui.close_menu();
                    }
                    if kind == "zip" && ui.button("Extract to project").clicked() {
                        save = Some((index, "extract"));
                        ui.close_menu();
                    }
                    if kind == "zip" && ui.button("Import to Obsidian and allow AI retrieval")
                        .on_hover_text("Allows project employees to retrieve these notes and include relevant excerpts in future AI requests.")
                        .clicked() {
                        save = Some((index, "vault"));
                        ui.close_menu();
                    }
                    if ui.button("Remove attachment").clicked() {
                        remove = Some(index);
                        ui.close_menu();
                    }
                });
                response.response.on_hover_text("Review local attachment");
            }
        });
        if let Some((path, format)) = listen {
            self.chat.import_audio = None;
            match play_audio(&path, &format) {
                Ok(player) => self.chat.import_audio = Some(player),
                Err(error) => self.notice = format!("Audio preview requires FFplay: {error}"),
            }
        }
        if let Some((index, destination)) = save {
            self.send(
                "local_import_saved",
                "/v1/imports/save",
                Some(json!({"receipt":self.chat.local_files[index],"destination":destination,"allow_vault_retrieval":destination=="vault"})),
            );
        }
        if let Some(index) = remove {
            let removed = self.chat.local_files.remove(index);
            self.chat.import_previews.remove(&removed.id);
            self.chat.share_imports = false;
        }
        if !self.chat.local_files.is_empty() {
            ui.checkbox(
                &mut self.chat.share_imports,
                "Allow selected AI providers to analyze these imports",
            );
        }
    }
}
