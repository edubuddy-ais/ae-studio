use super::*;
use std::{
    collections::{HashMap, HashSet},
    time::SystemTime,
};

const MAX_NOTE_BYTES: usize = 128 * 1024;
const MAX_INDEX_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct VaultIndex {
    notes: HashMap<PathBuf, IndexedNote>,
}

struct IndexedNote {
    stamp: Option<SystemTime>,
    size: u64,
    text: String,
    lowercase: String,
}

impl VaultIndex {
    fn search(&mut self, base: &FsPath, roots: &[(PathBuf, bool)], query: &str) -> Vec<Value> {
        let mut seen = HashSet::new();
        let words: Vec<_> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .map(str::to_lowercase)
            .filter(|w| seen.insert(w.clone()))
            .take(20)
            .collect();
        if words.is_empty() {
            return vec![];
        }
        let mut retained = HashSet::new();
        let mut bytes = 0;
        let mut results = Vec::new();
        for (priority, (root, common)) in roots.iter().enumerate() {
            let entries = WalkDir::new(root)
                .follow_links(false)
                .max_depth(8)
                .sort_by_file_name()
                .into_iter()
                .filter_entry(|e| {
                    e.depth() == 0
                        || (!e.file_name().to_string_lossy().starts_with('.')
                            && !(*common && e.depth() == 1 && e.file_name() == "Ae Studio"))
                })
                .filter_map(Result::ok)
                .take(3000);
            for entry in entries {
                let path = entry.path();
                if !entry.file_type().is_file()
                    || !path
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                {
                    continue;
                }
                let Ok(metadata) = entry.metadata() else {
                    continue;
                };
                if metadata.len() > MAX_NOTE_BYTES as u64
                    || bytes + metadata.len() as usize > MAX_INDEX_BYTES
                {
                    continue;
                }
                let stamp = metadata.modified().ok();
                if !self.notes.get(path).is_some_and(|old| {
                    stamp.is_some() && old.stamp == stamp && old.size == metadata.len()
                }) {
                    if !within(path, root) {
                        continue;
                    }
                    let Some(text) = read_small(path, MAX_NOTE_BYTES) else {
                        continue;
                    };
                    let lowercase = text.to_lowercase();
                    self.notes.insert(
                        path.to_path_buf(),
                        IndexedNote {
                            stamp,
                            size: metadata.len(),
                            text,
                            lowercase,
                        },
                    );
                }
                let note = &self.notes[path];
                bytes += note.size as usize;
                retained.insert(path.to_path_buf());
                let score = words
                    .iter()
                    .filter(|word| note.lowercase.contains(word.as_str()))
                    .count();
                if score == 0 {
                    continue;
                }
                let excerpt = note
                    .text
                    .lines()
                    .filter(|line| {
                        let lower = line.to_lowercase();
                        words.iter().any(|word| lower.contains(word.as_str()))
                    })
                    .take(8)
                    .collect::<Vec<_>>()
                    .join("\n");
                let relative = path
                    .strip_prefix(base)
                    .unwrap_or(path)
                    .to_string_lossy()
                    .to_string();
                let links = note
                    .text
                    .split("[[")
                    .skip(1)
                    .filter_map(|s| s.split_once("]]").map(|(target, _)| target))
                    .filter(|s| !s.trim().is_empty() && s.len() <= 150)
                    .take(12)
                    .collect::<Vec<_>>();
                results.push((
                    priority == 0,
                    score,
                    relative,
                    chars(&excerpt, 650),
                    links.into_iter().map(ToOwned::to_owned).collect::<Vec<_>>(),
                ));
            }
        }
        self.notes.retain(|path, _| retained.contains(path));
        results.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
        results
            .into_iter()
            .take(4)
            .map(|(verified, _, path, excerpt, links)| json!({
                "path": path, "excerpt": excerpt, "links": links, "verified_project_note": verified
            }))
            .collect()
    }
}

pub fn find(a: &App, query: &str) -> Result<Vec<Value>, String> {
    // Visit verified/project history before shared notes so large root folders cannot
    // starve project-specific context. Sibling Ae Studio workspaces are excluded.
    let roots = [
        (workflow::note_dir(a, "Verified")?, false),
        (workflow::note_dir(a, "Handoffs")?, false),
        (a.vault.clone(), true),
    ];
    let mut index = a
        .vault_index
        .lock()
        .map_err(|_| "Vault index unavailable")?;
    Ok(index.search(&a.vault, &roots, query))
}

#[derive(Deserialize)]
pub struct SaveNote {
    id: String,
    markdown: String,
    expected: Option<String>,
}

pub async fn save_note(
    State(a): State<App>,
    headers: HeaderMap,
    Json(note): Json<SaveNote>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if !valid_id(&note.id) || note.markdown.trim().is_empty() || note.markdown.len() > 24_000 {
        return Err(bad("Use a note ID and up to 24 KB of verified Markdown"));
    }
    let safe = providers::redact(&a, note.markdown);
    let folder = workflow::note_dir(&a, "Verified").map_err(bad)?;
    let path = folder.join(format!("{}.md", note.id));
    let _index = a.vault_index.lock().map_err(internal)?;
    if path.exists() {
        let existing =
            read_small(&path, MAX_NOTE_BYTES).ok_or_else(|| bad("Existing note is unreadable"))?;
        let revision = hash(&existing);
        if note.expected.as_deref() != Some(revision.as_str()) {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "Verified note already exists or has changed".into(),
            ));
        }
        let archive = workflow::note_dir(&a, "Revisions")
            .map_err(bad)?
            .join(format!("{}-{}.md", note.id, revision));
        if !archive.exists() {
            assets::write_atomic(&archive, &existing)?;
        }
    } else if note.expected.is_some() {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "The prior revision is missing".into(),
        ));
    }
    let markdown = format!(
        "# {}\n\nOwner marked this note verified.\n\n{}",
        note.id, safe
    );
    assets::write_atomic(&path, &markdown)?;
    Ok(Json(json!({
        "id":note.id,"path":path.strip_prefix(&a.vault).unwrap_or(&path),
        "revision":hash(&markdown),"state":"saved"
    })))
}
