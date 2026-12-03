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
    overflow: HashMap<PathBuf, (SystemTime, u64, [u64; 8])>,
}

struct IndexedNote {
    stamp: Option<SystemTime>,
    size: u64,
    text: String,
    lowercase: String,
}

// Compact negative lookup for notes beyond the full-text cache. A possible hit
// still reads the original file and checks the complete search terms.
fn signature(text: &str) -> [u64; 8] {
    let mut bits = [0u64; 8];
    for trigram in text.as_bytes().windows(3) {
        let slot =
            (trigram[0] as usize * 251 + trigram[1] as usize * 43 + trigram[2] as usize) % 512;
        bits[slot / 64] |= 1 << (slot % 64);
    }
    bits
}

impl VaultIndex {
    fn search(&mut self, base: &FsPath, roots: &[(PathBuf, bool)], query: &str) -> Vec<Value> {
        let mut seen = HashSet::new();
        let mut words: Vec<_> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .map(str::to_lowercase)
            .filter(|w| seen.insert(w.clone()))
            .take(20)
            .collect();
        if words.is_empty() {
            return vec![];
        }
        let exact = words.len();
        for group in [
            &["cooldown", "debounce"][..],
            &["rig", "rigging", "armature", "skeleton"],
            &["hud", "interface"],
            &["vfx", "particles", "emitters"],
            &["sfx", "audio", "sounds"],
            &["replication", "networking", "remoteevent"],
            &["datastore", "persistence"],
        ] {
            if group.iter().any(|term| words[..exact].iter().any(|word| word == term)) {
                for term in group {
                    if words.len() >= exact + 12 { break; }
                    if seen.insert((*term).to_owned()) { words.push((*term).to_owned()); }
                }
            }
        }
        let rank = |text: &str| words.iter().enumerate()
            .filter(|(_, word)| text.contains(word.as_str()))
            .map(|(index, _)| if index < exact { 3 } else { 1 })
            .sum::<usize>();
        let signatures: Vec<_> = words.iter().map(|w| signature(w)).collect();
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
                .take(32_000);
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
                if metadata.len() > MAX_NOTE_BYTES as u64 {
                    continue;
                }
                let stamp = metadata.modified().ok();
                let cache_text = bytes + metadata.len() as usize <= MAX_INDEX_BYTES;
                retained.insert(path.to_path_buf());
                let transient;
                let note = if !cache_text {
                    self.notes.remove(path);
                    if let Some((date, size, bits)) = self.overflow.get(path) {
                        if Some(*date) == stamp
                            && *size == metadata.len()
                            && !signatures.iter().any(|query| {
                                query
                                    .iter()
                                    .zip(bits)
                                    .all(|(need, have)| need & have == *need)
                            })
                        {
                            continue;
                        }
                    }
                    if !within(path, root) {
                        continue;
                    }
                    let Some(text) = read_small(path, MAX_NOTE_BYTES) else {
                        continue;
                    };
                    let lowercase = text.to_lowercase();
                    if let Some(stamp) = stamp {
                        self.overflow.insert(
                            path.to_path_buf(),
                            (stamp, metadata.len(), signature(&lowercase)),
                        );
                    }
                    transient = IndexedNote {
                        stamp,
                        size: metadata.len(),
                        text,
                        lowercase,
                    };
                    &transient
                } else {
                    self.overflow.remove(path);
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
                    bytes += metadata.len() as usize;
                    &self.notes[path]
                };
                let score = rank(&note.lowercase);
                if score == 0 {
                    continue;
                }
                // Rank overlapping passages, including long single-line notes.
                let mut excerpt = "";
                let mut best = 0;
                let mut start = 0;
                while start < note.text.len() {
                    let mut end = (start + 650).min(note.text.len());
                    while !note.text.is_char_boundary(end) {
                        end -= 1;
                    }
                    let passage = &note.text[start..end];
                    let lower = passage.to_lowercase();
                    let relevance = rank(&lower);
                    if relevance > best {
                        excerpt = passage;
                        best = relevance;
                    }
                    if end == note.text.len() || best == score {
                        break;
                    }
                    start = end.saturating_sub(80);
                    while !note.text.is_char_boundary(start) {
                        start += 1;
                    }
                }
                let mut tags = Vec::new();
                for token in note.text.split_whitespace() {
                    if let Some(tag) = token.strip_prefix('#') {
                        let label = tag.trim_end_matches([',', '.', ';', ')', ']']);
                        if !label.is_empty()
                            && label.len() <= 80
                            && label
                                .chars()
                                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '/'))
                            && !tags.contains(&label)
                        {
                            tags.push(label);
                            if tags.len() == 12 {
                                break;
                            }
                        }
                    }
                }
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
                    excerpt.to_owned(),
                    links.into_iter().map(ToOwned::to_owned).collect::<Vec<_>>(),
                    tags.into_iter().map(ToOwned::to_owned).collect::<Vec<_>>(),
                ));
            }
        }
        self.overflow.retain(|path, _| retained.contains(path));
        self.notes.retain(|path, _| retained.contains(path));
        results.sort_unstable_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        results
            .into_iter()
            .take(4)
            .map(|(verified, _, path, excerpt, links,tags)| json!({
                "path": path, "excerpt": excerpt, "links": links, "tags":tags,"verified_project_note": verified
            }))
            .collect()
    }
}

pub(crate) fn record_regression(a: &App, db: &Connection, task: i64, path: &str, source: &str, suite: &Value) -> Result<String, String> {
    let cases = suite["cases"].as_array().ok_or("Missing standalone test cases")?.len();
    let suite_hash = hash(&suite.to_string());
    let markdown = format!("# Standalone Luau regression\n\n#codex #qa-engineer\n\nProject file: {path}\nSource SHA-256: {source}\nTest suite SHA-256: {suite_hash}\n\n{cases} owner-defined standalone test cases passed for this source revision. Gameplay requires a Studio run.\n");
    let receipt = hash(&markdown);
    let folder = workflow::note_dir(a, "Test receipts")?;
    let file = folder.join(format!("{receipt}.md"));
    if !file.try_exists().map_err(|_| "Cannot inspect the vault receipt")? {
        assets::install_snapshot(&file, &markdown, false).map_err(|_| "Cannot write the vault receipt")?;
    }
    if !fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file())
        || read_small(&file, 4096).as_deref() != Some(markdown.as_str()) {
        return Err("The existing vault receipt changed. The original was preserved.".into());
    }
    let info = json!({"receipt":receipt,"path":path,"source_hash":source,"suite_hash":suite_hash,"cases":cases}).to_string();
    db.execute("INSERT INTO memory_events(task_id,kind,detail) SELECT ?1,'vault_regression_receipt',?2
                WHERE NOT EXISTS(SELECT 1 FROM memory_events WHERE kind='vault_regression_receipt' AND detail=?2)",
                params![task,info]).map_err(|_| "Could not index the test receipt")?;
    Ok(receipt)
}

fn verified_receipt(a: &App, file: &FsPath) -> Option<String> {
    let id = file.file_stem()?.to_str()?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let note = read_small(file, 4096)?;
    if hash(&note) != id { return None; }
    let info: String = a.db.lock().ok()?.query_row(
        "SELECT detail FROM memory_events WHERE kind='vault_regression_receipt'
         AND json_extract(detail,'$.receipt')=?1 LIMIT 1", [id], |r| r.get(0)).ok()?;
    let info: Value = serde_json::from_str(&info).ok()?;
    let path = info["path"].as_str()?;
    let digest = info["source_hash"].as_str()?;
    let current = assets::target(a, path).ok().and_then(|path| assets::current(&path).ok()).flatten();
    let state = if current.as_deref().is_some_and(|text| hash(text) == digest) {
        "The project file still matches."
    } else { "Historical result. The current project file differs or is unavailable." };
    Some(format!("{state} {} standalone Luau test cases passed for {path} at SHA-256 {digest}. Studio gameplay requires separate evidence.", info["cases"]))
}

pub fn find(a: &App, query: &str) -> Result<Vec<Value>, String> {
    // Visit verified/project history before shared notes so large root folders cannot
    // starve project-specific context. Sibling Ae Studio workspaces are excluded.
    let roots = [
        (workflow::note_dir(a, "Verified")?, false),
        (workflow::note_dir(a, "Test receipts")?, false),
        (workflow::note_dir(a, "Handoffs")?, false),
        (a.vault.clone(), true),
    ];
    let mut index = a
        .vault_index
        .lock()
        .map_err(|_| "Vault index unavailable")?;
    let mut matches = index.search(&a.vault, &roots, query);
    drop(index);
    matches.retain_mut(|item| {
        let Some(path) = item["path"].as_str() else { return false };
        let file = a.vault.join(path);
        if file.parent() != Some(roots[1].0.as_path()) { return true; }
        let Some(summary) = verified_receipt(a, &file) else { return false };
        item["evidence_kind"] = json!("standalone_regression");
        item["excerpt"] = json!(summary);
        true
    });
    for item in &mut matches {
        if let Some(excerpt) = item["excerpt"].as_str() {
            item["excerpt"] = json!(providers::redact(a, excerpt.to_owned()));
        }
    }
    Ok(matches)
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

#[derive(Deserialize)]
pub struct ArchiveNote {
    expected: String,
}

fn current_note(a: &App, id: &str) -> ResultApi<(PathBuf, String)> {
    if !valid_id(id) {
        return Err(bad("Invalid verified note ID"));
    }
    let dir = workflow::note_dir(a, "Verified").map_err(bad)?;
    let path = dir.join(format!("{id}.md"));
    if !within(&path, &dir) || !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(bad("Verified project note unavailable"));
    }
    let text = read_small(&path, MAX_NOTE_BYTES).ok_or_else(|| bad("Note is unreadable"))?;
    Ok((path, text))
}

pub async fn inspect_note(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let (_, text) = current_note(&a, &id)?;
    let prefix = format!("# {id}\n\nOwner marked this note verified.\n\n");
    Ok(Json(
        json!({"id":id,"revision":hash(&text),"markdown":providers::redact(&a,text.strip_prefix(&prefix).unwrap_or(&text).to_owned())}),
    ))
}

pub async fn archive_note(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(note): Json<ArchiveNote>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let mut index = a.vault_index.lock().map_err(internal)?;
    let (path, text) = current_note(&a, &id)?;
    let revision = hash(&text);
    if revision != note.expected {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Note changed; load its current revision".into(),
        ));
    }
    let dir = workflow::note_dir(&a, "Revisions").map_err(bad)?;
    let archive = dir.join(format!("{id}-{revision}-archived.md"));
    // Keep an exact recoverable version before removing the active note.
    assets::write_atomic(&archive, &text)?;
    fs::remove_file(&path).map_err(internal)?;
    index.notes.remove(&path);
    index.overflow.remove(&path);
    Ok(Json(
        json!({"id":id,"state":"archived","revision":revision}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrieval_expands_domain_concepts_but_prefers_literal_matches() {
        let dir = env::temp_dir().join(format!("drz-concepts-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("armature.md"), "Bind meshes to the armature").unwrap();
        let roots = [(dir.clone(), false)];
        let mut index = VaultIndex::default();
        assert_eq!(index.search(&dir, &roots, "rigging")[0]["path"], "armature.md");
        fs::write(dir.join("rigging.md"), "Rigging reference").unwrap();
        assert_eq!(index.search(&dir, &roots, "rigging")[0]["path"], "rigging.md");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn note_after_text_cache_limit_remains_searchable_and_editable() {
        let dir = env::temp_dir().join(format!("ae-vault-index-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        for n in 0..34 {
            fs::write(dir.join(format!("{n:02}.md")), "a".repeat(MAX_NOTE_BYTES)).unwrap();
        }
        let late = dir.join("z.md");
        fs::write(&late, "constellation benchmark").unwrap();
        let roots = [(dir.clone(), false)];
        let mut index = VaultIndex::default();
        assert_eq!(
            index.search(&dir, &roots, "constellation")[0]["path"],
            "z.md"
        );
        // Exercise the compact index as well as the initial scan.
        assert!(index.search(&dir, &roots, "unrelated").is_empty());
        fs::write(late, "approved lighting revision").unwrap();
        assert_eq!(index.search(&dir, &roots, "lighting")[0]["path"], "z.md");
        assert!(index.search(&dir, &roots, "constellation").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
