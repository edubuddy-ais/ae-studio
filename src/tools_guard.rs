use super::*;

pub fn active(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM settings WHERE name='external_tool')",
        [],
        |row| row.get(0),
    )
}

#[derive(Deserialize)]
pub struct Start {
    tool: String,
}

pub async fn begin(
    State(a): State<App>,
    headers: HeaderMap,
    Json(start): Json<Start>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock
        || ![
            "blender",
            "mcp-list",
            "mcp-status",
            "mcp-call",
            "upload",
            "vfx",
        ]
        .contains(&start.tool.as_str())
    {
        return Err(bad("Choose an available tool in a live session"));
    }
    let db = a.db.lock().map_err(internal)?;
    if !workflow::is_paused(&db).map_err(internal)? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Pause the agent queue first".into(),
        ));
    }
    assets::require_idle(&db)?;
    let lease = new_key();
    db.execute(
        "INSERT INTO settings(name,value) VALUES('external_tool',?1)",
        [hash(&lease)],
    )
    .map_err(internal)?;
    Ok(Json(json!({"lease":lease})))
}

#[derive(Deserialize)]
pub struct Finish {
    lease: String,
}

pub async fn end(
    State(a): State<App>,
    headers: HeaderMap,
    Json(finish): Json<Finish>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let db = a.db.lock().map_err(internal)?;
    let changed = db
        .execute(
            "DELETE FROM settings WHERE name='external_tool' AND value=?1",
            [hash(&finish.lease)],
        )
        .map_err(internal)?;
    if changed != 1 {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Tool reservation not found".into(),
        ));
    }
    Ok(Json(json!({"released":true})))
}

pub(crate) struct InternalLease {
    db: Arc<Mutex<Connection>>,
    fingerprint: String,
}

impl InternalLease {
    pub(crate) fn acquire(a: &App) -> ResultApi<Self> {
        let db = a.db.lock().map_err(internal)?;
        assets::require_idle(&db)?;
        let fingerprint = hash(&new_key());
        db.execute(
            "INSERT INTO settings(name,value) VALUES('external_tool',?1)",
            [&fingerprint],
        )
        .map_err(internal)?;
        Ok(Self {
            db: a.db.clone(),
            fingerprint,
        })
    }
}

impl Drop for InternalLease {
    fn drop(&mut self) {
        if let Ok(db) = self.db.lock() {
            let _ = db.execute(
                "DELETE FROM settings WHERE name='external_tool' AND value=?1",
                [&self.fingerprint],
            );
        }
    }
}
