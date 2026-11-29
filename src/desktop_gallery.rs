use super::*;
use std::{collections::HashSet, path::Path};

struct ThumbnailJob {
    revision: u64,
    root: PathBuf,
    path: String,
}

type Thumbnail = (u64, String, Option<egui::ColorImage>);

pub(super) struct Gallery {
    pub category: usize,
    revision: u64,
    jobs: mpsc::SyncSender<ThumbnailJob>,
    results: mpsc::Receiver<Thumbnail>,
    cached: HashMap<String, Option<egui::TextureHandle>>,
    queued: HashSet<String>,
    order: std::collections::VecDeque<String>,
}

impl Gallery {
    pub fn new(ctx: egui::Context) -> Self {
        let (jobs, work) = mpsc::sync_channel::<ThumbnailJob>(12);
        let (ready, results) = mpsc::sync_channel(12);
        std::thread::spawn(move || {
            while let Ok(job) = work.recv() {
                let pixels = thumbnail(&job.root, Path::new(&job.path));
                if ready.send((job.revision, job.path, pixels)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            category: 0,
            revision: 0,
            jobs,
            results,
            cached: HashMap::new(),
            queued: HashSet::new(),
            order: Default::default(),
        }
    }

    pub fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.cached.clear();
        self.queued.clear();
        self.order.clear();
    }

    pub fn collect(&mut self, ctx: &egui::Context) {
        while let Ok((revision, path, image)) = self.results.try_recv() {
            if self.revision != revision {
                continue;
            }
            self.queued.remove(&path);
            let texture =
                image.map(|pixels| ctx.load_texture(&path, pixels, egui::TextureOptions::LINEAR));
            if self.cached.len() >= 96 {
                if let Some(oldest) = self.order.pop_front() {
                    self.cached.remove(&oldest);
                }
            }
            self.order.push_back(path.clone());
            self.cached.insert(path, texture);
        }
    }

    pub fn image(&mut self, root: &Path, path: &str) -> Option<&egui::TextureHandle> {
        if root.is_absolute() && !self.cached.contains_key(path) && !self.queued.contains(path) {
            let job = ThumbnailJob {
                revision: self.revision,
                root: root.to_owned(),
                path: path.to_owned(),
            };
            if self.jobs.try_send(job).is_ok() {
                self.queued.insert(path.to_owned());
            }
        }
        self.cached.get(path).and_then(Option::as_ref)
    }
}

fn thumbnail(root: &Path, relative: &Path) -> Option<egui::ColorImage> {
    let root = root.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    if !path.starts_with(&root) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > 8_000_000 {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(208, 128).into_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}
