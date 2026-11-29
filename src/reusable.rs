use super::*;
use std::io::{Read, Write};

const ENTRY_LIMIT: usize = 8 * 1024 * 1024;
const TOTAL_LIMIT: i64 = 128 * 1024 * 1024;

fn store(a: &App) -> ResultApi<Connection> {
    let path = env::var_os("AE_REUSABLE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("reusable"));
    fs::create_dir_all(&path).map_err(internal)?;
    let file = path.join(if a.mock {
        "mock-library.sqlite"
    } else {
        "library.sqlite"
    });
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink())
        || fs::symlink_metadata(&file).is_ok_and(|m| !m.is_file() || m.file_type().is_symlink())
    {
        return Err(bad("Unsafe reusable library directory"));
    }
    let db = Connection::open(file).map_err(internal)?;
    db.busy_timeout(Duration::from_secs(3)).map_err(internal)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY, name TEXT NOT NULL, kind TEXT NOT NULL,
        digest TEXT NOT NULL, bytes BLOB NOT NULL, UNIQUE(kind,digest))",
    ).map_err(internal)?;
    Ok(db)
}

pub async fn list(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = store(&a)?;
    let mut q = db
        .prepare("SELECT id,name,kind,digest,length(bytes) FROM entries ORDER BY id DESC LIMIT 100")
        .map_err(internal)?;
    let entries = q
        .query_map([], |r| {
            Ok(json!({
                "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,
                "digest":r.get::<_,String>(3)?,"bytes":r.get::<_,i64>(4)?
            }))
        })
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    Ok(Json(json!(entries)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    path: String,
}

fn kind(path: &FsPath) -> ResultApi<String> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ![
        "lua", "luau", "json", "md", "txt", "png", "jpg", "jpeg", "wav", "ogg", "mp3", "fbx",
        "glb", "obj", "blend", "rbxm", "rbxmx",
    ]
    .contains(&ext.as_str())
    {
        return Err(bad("Unsupported reusable asset or script format"));
    }
    Ok(ext)
}

pub async fn save(
    State(a): State<App>,
    h: HeaderMap,
    Json(request): Json<Save>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let source = assets::project_path(&a, &request.path)?;
    let ext = kind(&source)?;
    if !fs::symlink_metadata(&source).map_err(internal)?.is_file() {
        return Err(bad("Select a regular project file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(&source)
        .map_err(internal)?
        .take(ENTRY_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(internal)?;
    if bytes.is_empty() || bytes.len() > ENTRY_LIMIT {
        return Err(bad("Library files must be nonempty and at most 8 MiB"));
    }
    if ["lua", "luau", "json", "md", "txt"].contains(&ext.as_str()) {
        let text =
            std::str::from_utf8(&bytes).map_err(|_| bad("Text library entries require UTF-8"))?;
        if providers::redact(&a, text.to_owned()) != text {
            return Err(bad("Remove credentials before sharing this file"));
        }
    }
    let digest = hex::encode(Sha256::digest(&bytes));
    let mut db = store(&a)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(internal)?;
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM entries WHERE kind=?1 AND digest=?2",
            params![ext, digest],
            |r| r.get::<_, i64>(0),
        )
        .optional()
        .map_err(internal)?
    {
        return Ok(Json(json!({"id":id,"digest":digest,"deduplicated":true})));
    }
    let (size, count): (i64, i64) = tx
        .query_row(
            "SELECT COALESCE(SUM(length(bytes)),0),COUNT(*) FROM entries",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(internal)?;
    if size + bytes.len() as i64 > TOTAL_LIMIT || count >= 100 {
        return Err(bad("Reusable library has reached its storage limit"));
    }
    let name = source
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| bad("Invalid source name"))?;
    tx.execute(
        "INSERT INTO entries(name,kind,digest,bytes) VALUES(?1,?2,?3,?4)",
        params![name, ext, digest, bytes],
    )
    .map_err(internal)?;
    let id = tx.last_insert_rowid();
    tx.commit().map_err(internal)?;
    Ok(Json(json!({"id":id,"digest":digest,"deduplicated":false})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Add {
    pub(crate) destination: String,
    pub(crate) digest: String,
}

pub async fn add(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(request): Json<Add>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let storage = store(&a)?;
    let (ext, bytes): (String, Vec<u8>) = storage
        .query_row(
            "SELECT kind,bytes FROM entries WHERE id=?1 AND digest=?2",
            params![id, request.digest],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Review the current exact library entry"))?;
    if hex::encode(Sha256::digest(&bytes)) != request.digest {
        return Err(bad("Library fingerprint verification failed"));
    }
    let db = a.db.lock().map_err(internal)?;
    assets::require_idle(&db)?;
    copy_new(&a, &request, &ext, &bytes)
}

pub(crate) fn copy_new(a: &App, request: &Add, ext: &str, bytes: &[u8]) -> ResultApi<Json<Value>> {
    let path = assets::project_path(a, &request.destination)?;
    if kind(&path)? != ext {
        return Err(bad("Destination must use the saved file format"));
    }
    // Publish the completed copy without overwriting a file that appeared during the operation.
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let temp = path.with_file_name(format!(".reuse-{}.tmp", hex::encode(nonce)));
    let write = || -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::hard_link(&temp, &path)
    };
    let result = write();
    let _ = fs::remove_file(&temp);
    if let Err(error) = result {
        return if error.kind() == std::io::ErrorKind::AlreadyExists {
            Err(ApiError(
                StatusCode::CONFLICT,
                "Destination already exists".into(),
            ))
        } else {
            Err(internal(error))
        };
    }
    Ok(Json(
        json!({"path":request.destination,"digest":request.digest,"bytes":bytes.len()}),
    ))
}
