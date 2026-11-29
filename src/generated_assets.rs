//! Project-scoped receipts for locally rendered files.
use super::*;
use std::io::Read;

pub(crate) fn workspace(a: &App) -> ResultApi<String> {
    Ok(a.project
        .canonicalize()
        .map_err(internal)?
        .to_string_lossy()
        .into_owned())
}
pub fn record(a: &App, source: &str, owner: &str, origin: i64, bytes: &[u8]) -> ResultApi<()> {
    let db = a.db.lock().map_err(internal)?;
    db.execute("INSERT INTO generated_assets(project,source,owner,origin,digest,bytes) VALUES(?1,?2,?3,?4,?5,?6)",
        params![workspace(a)?,source,owner,origin,hex::encode(Sha256::digest(bytes)),bytes.len() as i64]).map_err(internal)?;
    Ok(())
}
pub async fn list(State(a): State<App>, headers: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q=db.prepare("SELECT id,source,owner,origin,digest,bytes,created FROM generated_assets WHERE project=?1 ORDER BY id DESC LIMIT 120").map_err(internal)?;
    let rows=q.query_map([workspace(&a)?],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"source":r.get::<_,String>(1)?,
        "owner":r.get::<_,String>(2)?,"origin":r.get::<_,i64>(3)?,"digest":r.get::<_,String>(4)?,"bytes":r.get::<_,i64>(5)?,"created":r.get::<_,String>(6)?}))).map_err(internal)?;
    let mut out = Vec::new();
    for row in rows {
        let mut row = row.map_err(internal)?;
        let Ok(path) = roblox_upload::path(&a, row["source"].as_str().unwrap_or("")) else {
            continue;
        };
        if !fs::metadata(&path).is_ok_and(|m| Some(m.len()) == row["bytes"].as_u64()) {
            continue;
        }
        row["path"] = json!(path.canonicalize().map_err(internal)?);
        out.push(row);
    }
    Ok(Json(json!(out)))
}

pub async fn export(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(request): Json<reusable::Add>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let db = a.db.lock().map_err(internal)?;
    assets::require_idle(&db)?;
    let source: String = db
        .query_row(
            "SELECT source FROM generated_assets WHERE id=?1 AND project=?2 AND digest=?3",
            params![id, workspace(&a)?, request.digest],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Review the current generated asset"))?;
    let path = roblox_upload::path(&a, &source)?;
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .map_err(internal)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(internal)?;
    if bytes.len() > 8 * 1024 * 1024 || hex::encode(Sha256::digest(&bytes)) != request.digest {
        return Err(bad("Generated asset changed"));
    }
    reusable::copy_new(
        &a,
        &request,
        path.extension().and_then(|v| v.to_str()).unwrap_or(""),
        &bytes,
    )
}
