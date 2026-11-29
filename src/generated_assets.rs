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

/// Artifacts from CEO-accepted deliveries in this conversation only.
pub(crate) fn thread_handoffs(a: &App, thread: i64, revision: i64) -> ResultApi<Vec<Value>> {
    let project = workspace(a)?;
    let candidates = {
        let db = a.db.lock().map_err(internal)?;
        let mut query = db
            .prepare(
                "SELECT g.id,g.source,g.owner,g.origin,g.digest,g.bytes
             FROM generated_assets g JOIN studio_mission_tasks mt ON mt.task_id=g.origin
             JOIN tasks t ON t.id=mt.task_id AND t.agent=g.owner
             JOIN company_revisions r USING(workflow_id)
             JOIN company_reviews review ON review.workflow_id=r.workflow_id
             WHERE g.project=?1 AND r.thread_id=?2 AND r.revision<=?3 AND mt.phase='delivery'
               AND review.phase='delivery' AND review.decision='approve'
               AND ((g.owner='claude' AND g.source LIKE 'model/%')
                    OR (g.owner='artist' AND g.source LIKE 'art/%'))
             ORDER BY g.id DESC LIMIT 8",
            )
            .map_err(internal)?;
        let rows = query
            .query_map(params![project, thread, revision], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            })
            .map_err(internal)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(internal)?;
        rows
    };
    let mut verified = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (id, source, owner, task, digest, size) in candidates {
        if seen.contains(&task) {
            continue;
        }
        if !verified_bytes(a, &source, &digest).is_ok_and(|bytes| bytes.len() as i64 == size) {
            continue;
        }
        seen.insert(task);
        verified.push(
            json!({"id":id,"source":source,"owner":owner,"task":task,"digest":digest,"bytes":size}),
        );
    }
    Ok(verified)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArtifactRef {
    id: i64,
    digest: String,
}

fn verified_bytes(a: &App, source: &str, digest: &str) -> ResultApi<Vec<u8>> {
    let path = roblox_upload::path(a, source)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(internal)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(internal)?;
    if bytes.len() > 8 * 1024 * 1024 || hex::encode(Sha256::digest(&bytes)) != digest {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Generated asset changed".into(),
        ));
    }
    Ok(bytes)
}

pub(crate) fn resolve_references(a: &App, refs: &[ArtifactRef]) -> ResultApi<Vec<Value>> {
    if refs.len() > 4 {
        return Err(bad("Attach at most four generated assets"));
    }
    if refs.is_empty() {
        return Ok(Vec::new());
    }
    let project = workspace(a)?;
    let mut seen = std::collections::HashSet::new();
    let receipts = {
        let db = a.db.lock().map_err(internal)?;
        let mut q = db.prepare(
            "SELECT source,owner,origin FROM generated_assets WHERE project=?1 AND id=?2 AND digest=?3"
        ).map_err(internal)?;
        refs.iter()
            .map(|reference| {
                if !seen.insert(reference.id) {
                    return Err(bad("Attach each generated asset only once"));
                }
                q.query_row(params![project, reference.id, reference.digest], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .optional()
                .map_err(internal)?
                .ok_or_else(|| {
                    ApiError(
                        StatusCode::CONFLICT,
                        "The generated asset receipt is stale or belongs to another project".into(),
                    )
                })
            })
            .collect::<ResultApi<Vec<_>>>()?
    };
    refs.iter()
        .zip(receipts)
        .map(|(reference, (source, owner, origin))| {
            let bytes = verified_bytes(a, &source, &reference.digest)?;
            Ok(
                json!({"id":reference.id,"source":source,"owner":owner,"origin":origin,
            "digest":reference.digest,"bytes":bytes.len(),"owner_attached":true}),
            )
        })
        .collect()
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
    let bytes = verified_bytes(&a, &source, &request.digest)?;
    reusable::copy_new(
        &a,
        &request,
        path.extension().and_then(|v| v.to_str()).unwrap_or(""),
        &bytes,
    )
}
