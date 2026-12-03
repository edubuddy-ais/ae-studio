use super::*;

#[derive(Deserialize)]
pub struct Profile {
    id: String,
    name: String,
    lead: String,
    #[serde(default)]
    model: Option<String>,
    instructions: String,
    #[serde(default)]
    skills: Vec<String>,
}

pub struct Assignment {
    pub lead: String,
    pub model: Option<String>,
    pub instructions: String,
    pub skills: Vec<String>,
}

pub fn assignment(a: &App, id: &str) -> Result<Assignment, String> {
    if AGENTS.iter().any(|(name, _, _)| *name == id) {
        return Ok(Assignment {
            lead: id.into(),
            model: None,
            instructions: String::new(),
            skills: Vec::new(),
        });
    }
    let db = a.db.lock().map_err(|_| "Database unavailable")?;
    let row = db
        .query_row(
            "SELECT lead,instructions,skills,(SELECT value FROM settings WHERE name='profile_model.'||id) FROM agent_profiles WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|_| "Cannot read agent profile")?
        .ok_or("Unknown agent profile")?;
    Ok(Assignment {
        lead: row.0,
        model: row.3,
        instructions: row.1,
        skills: serde_json::from_str(&row.2).map_err(|_| "Invalid agent profile skills")?,
    })
}

pub fn list(a: &App) -> ResultApi<Vec<Value>> {
    let db = a.db.lock().map_err(internal)?;
    let mut stmt = db
        .prepare("SELECT id,name,lead,instructions,skills,(SELECT value FROM settings WHERE name='profile_model.'||id) FROM agent_profiles ORDER BY name,id")
        .map_err(internal)?;
    let rows = stmt
        .query_map([], |row| {
            let skills: String = row.get(4)?;
            Ok(json!({
                "id":row.get::<_, String>(0)?,"name":row.get::<_, String>(1)?,
                "lead":row.get::<_, String>(2)?,"instructions":row.get::<_, String>(3)?,
                "skills":serde_json::from_str::<Vec<String>>(&skills).unwrap_or_default(),
                "model":row.get::<_, Option<String>>(5)?,
                "role":"specialist",
            }))
        })
        .map_err(internal)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)
}

fn ensure_inactive(db: &Connection, id: &str) -> ResultApi<()> {
    let active: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM tasks WHERE agent=?1 AND status IN ('queued','running','cancelling'))",
        [id], |row| row.get(0),
    ).map_err(internal)?;
    if active {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Finish or cancel this profile's active tasks first".into(),
        ));
    }
    Ok(())
}

pub async fn save(
    State(a): State<App>,
    headers: HeaderMap,
    Json(profile): Json<Profile>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if !profile.id.starts_with("custom-")
        || profile.id.len() <= "custom-".len()
        || !valid_id(&profile.id)
        || profile.name.trim().is_empty()
        || profile.name.len() > 100
        || !["claude", "codex", "gemini"].contains(&profile.lead.as_str())
        || profile.model.as_deref().is_some_and(|model| {
            !model.is_empty() && (profile.lead == "gemini" || !usage_policy::valid_model(model))
        })
        || profile.instructions.trim().is_empty()
        || profile.instructions.len() > 4000
        || profile.skills.len() > 4
        || !profile.skills.iter().all(|id| valid_id(id))
    {
        return Err(bad(
            "Choose a custom- ID, display name, lead connection and bounded instructions",
        ));
    }
    let instructions = providers::redact(&a, profile.instructions);
    let mut db = a.db.lock().map_err(internal)?;
    ensure_inactive(&db, &profile.id)?;
    let tx = db.transaction().map_err(internal)?;
    tx.execute(
        "INSERT INTO agent_profiles(id,name,lead,instructions,skills) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name,lead=excluded.lead,
             instructions=excluded.instructions,skills=excluded.skills",
        params![
            profile.id,
            profile.name,
            profile.lead,
            instructions,
            json!(profile.skills).to_string()
        ],
    )
    .map_err(internal)?;
    let model_key = format!("profile_model.{}", profile.id);
    if let Some(model) = profile.model.filter(|model| !model.is_empty()) {
        tx.execute("INSERT INTO settings(name,value) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
            params![model_key, model]).map_err(internal)?;
    } else {
        tx.execute("DELETE FROM settings WHERE name=?1", [model_key]).map_err(internal)?;
    }
    tx.commit().map_err(internal)?;
    Ok(Json(json!({"id":profile.id,"state":"saved"})))
}

pub async fn remove(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let mut db = a.db.lock().map_err(internal)?;
    ensure_inactive(&db, &id)?;
    let tx = db.transaction().map_err(internal)?;
    let count = tx
        .execute("DELETE FROM agent_profiles WHERE id=?1", [&id])
        .map_err(internal)?;
    if count == 0 {
        return Err(ApiError(
            StatusCode::NOT_FOUND,
            "Custom profile not found".into(),
        ));
    }
    tx.execute("DELETE FROM settings WHERE name=?1", [format!("profile_model.{id}")]).map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(Json(json!({"id":id,"state":"removed"})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mascot {
    family: String,
}

pub async fn mascot(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(choice): Json<Mascot>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    assignment(&a, &id).map_err(bad)?;
    let families = [
        "default",
        "claude",
        "codex",
        "gemini",
        "chatgpt",
        "deepseek",
        "grok",
        "astra",
        "sol",
        "elevenlabs",
    ];
    if !families.contains(&choice.family.as_str()) {
        return Err(bad("Unknown mascot"));
    }
    let db = a.db.lock().map_err(internal)?;
    db.execute(
        "INSERT OR REPLACE INTO settings(name,value) VALUES(?1,?2)",
        params![format!("mascot.{id}"), choice.family],
    )
    .map_err(internal)?;
    Ok(Json(json!({"agent":id,"mascot":choice.family})))
}
