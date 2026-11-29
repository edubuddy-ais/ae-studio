//! Bounded, dependency-ordered VFX/SFX discussion and owner-approved procedural audio.
use super::*;
use std::io::Write;

const RATE: usize = 22050;
const MAX_SECONDS: f32 = 12.0;
const FINAL_SCHEMA: &str = r#"Return only JSON {"status":"ready","cues":[{"kind":"slash","start":0.15,"duration":0.4,"gain":0.6,"seed":42}],"handoff":"Explain synchronization and spatial/mix settings"} or {"status":"needs_revision","cues":[],"handoff":"Unresolved differences"}. Kinds: impact, slash, laser, ui, rumble. At most eight cues. start 0..12 seconds, duration 0.05..5 seconds, end <=12 seconds, gain 0.05..1.0. Use only supported kinds; do not claim bespoke sound synthesis beyond these presets. If the preceding VFX revision does not support a shared plan, use needs_revision."#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief { brief: String }

fn turns(brief: &str) -> Vec<(&'static str,String,Vec<usize>)> {
    vec![
        ("vfx-designer",format!("AV discussion 1/4. Draft the Roblox VFX concept and precise cue timeline in seconds. Ask the SFX Designer about material, transients, sustain and impact alignment. No implementation. User brief:\n{brief}"),vec![]),
        ("sfx-designer",format!("AV discussion 2/4. Read the preceding VFX draft. Propose layered sounds and their exact timing, point out mismatches, and ask for specific visual adjustments where needed. No rendering. User brief:\n{brief}"),vec![0]),
        ("vfx-designer",format!("AV discussion 3/4. Read both earlier turns. Answer SFX questions explicitly and revise the shared effect timeline. State which cues you accept and which remain unresolved. No implementation. User brief:\n{brief}"),vec![0,1]),
        ("sfx-designer",format!("AV discussion 4/4. Read all earlier turns; reconcile the final VFX revision with sound timing. Keep the final recipe synchronized and flag unresolved issues instead of inventing agreement. {FINAL_SCHEMA}\nUser brief:\n{brief}"),vec![0,1,2]),
    ]
}

pub async fn plan(State(a):State<App>, h:HeaderMap, Json(b):Json<Brief>) -> ResultApi<(StatusCode,Json<Value>)> {
    auth(&a,&h)?;
    if b.brief.trim().is_empty() || b.brief.len()>4000 { return Err(bad("Provide a Roblox effect brief of at most 4000 bytes")); }
    let brief=workflow::redact(&b.brief);
    let mut db=a.db.lock().map_err(internal)?;
    let tx=db.transaction().map_err(internal)?;
    let n:i64=tx.query_row("SELECT count(*) FROM tasks WHERE status IN ('queued','running','cancelling')",[],|r|r.get(0)).map_err(internal)?;
    if n+4>40 { return Err(ApiError(StatusCode::TOO_MANY_REQUESTS,"Queue capacity exceeded".into())); }
    tx.execute("INSERT INTO workflows(title) VALUES('Roblox VFX/SFX planning discussion')",[]).map_err(internal)?;
    let wid=tx.last_insert_rowid();
    let mut ids:Vec<i64>=vec![];
    for (agent,prompt,dependencies) in turns(&brief) {
        tx.execute("INSERT INTO tasks(agent,prompt,skills) VALUES(?1,?2,'[]')",params![agent,prompt]).map_err(internal)?;
        let id=tx.last_insert_rowid();
        tx.execute("INSERT INTO workflow_steps(task_id,workflow_id) VALUES(?1,?2)",params![id,wid]).map_err(internal)?;
        for i in dependencies {
            tx.execute("INSERT INTO dependencies(task_id,requires_id) VALUES(?1,?2)",params![id,ids[i]]).map_err(internal)?;
        }
        ids.push(id);
    }
    tx.execute("INSERT INTO audiovisual_plans(workflow_id,vfx_draft,sfx_reply,vfx_revision,sfx_final) VALUES(?1,?2,?3,?4,?5)",params![wid,ids[0],ids[1],ids[2],ids[3]]).map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok((StatusCode::ACCEPTED,Json(json!({"workflow":wid,"tasks":ids,"note":"Four planning turns; no rendering or implementation until separately approved"}))))
}

fn results(db:&Connection,id:i64)->ResultApi<Vec<Value>> {
    let ids=db.query_row("SELECT vfx_draft,sfx_reply,vfx_revision,sfx_final FROM audiovisual_plans WHERE workflow_id=?1",[id],|r|Ok([r.get::<_,i64>(0)?,r.get(1)?,r.get(2)?,r.get(3)?])).optional().map_err(internal)?.ok_or_else(||ApiError(StatusCode::NOT_FOUND,"Discussion not found".into()))?;
    let mut rows=Vec::new();
    for (i,tid) in ids.iter().enumerate() {
        rows.push(db.query_row("SELECT agent,status,result FROM tasks WHERE id=?1",[tid],|r|Ok(json!({"turn":i+1,"task":tid,"agent":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,"result":r.get::<_,Option<String>>(2)?}))).map_err(internal)?);
    }
    Ok(rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cue { kind:String,start:f32,duration:f32,gain:f32,seed:u32 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe { status:String,cues:Vec<Cue>,handoff:String }

fn recipe(text:&str)->Result<Recipe,String> {
    // Only known provider wrapper lines and an optional whole JSON fence are accepted.
    let mut s=providers::response_body(text);
    if let Some(body)=s.strip_prefix("~~~json\n").or_else(||s.strip_prefix("~~~\n")) {
        s=body.strip_suffix("~~~").ok_or("Invalid JSON fence")?.trim();
    }
    // JSON is preferred. Standard Markdown fenced JSON is tolerated.
    let fence=char::from(96).to_string().repeat(3);
    let json_fence=format!("{fence}json\n");
    if let Some(body)=s.strip_prefix(&json_fence) {
        s=body.strip_suffix(&fence).ok_or("Invalid JSON fence")?.trim();
    }
    let r:Recipe=serde_json::from_str(s).map_err(|_|"Final SFX response is not a valid recipe")?;
    if r.status!="ready" || r.cues.is_empty() || r.cues.len()>8 || r.handoff.trim().is_empty() || r.handoff.len()>4000 {
        return Err("Discussion needs revision or has invalid cue count/handoff".into());
    }
    for c in &r.cues {
        if !["impact","slash","laser","ui","rumble"].contains(&c.kind.as_str()) ||
            !c.start.is_finite() || !c.duration.is_finite() || !c.gain.is_finite() ||
            c.start<0.0 || !(0.05..=5.0).contains(&c.duration) || c.start+c.duration>MAX_SECONDS ||
            !(0.05..=1.0).contains(&c.gain) { return Err("Invalid cue parameters".into()); }
    }
    Ok(r)
}
fn plan_hash(rows:&[Value])->String { hash(&json!(rows).to_string()) }
fn completed(rows:&[Value])->bool { rows.len()==4 && rows.iter().all(|r|r["status"].as_str()==Some("completed")) }

pub async fn list(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut statement = db.prepare(
        "SELECT workflow_id,w.title FROM audiovisual_plans p JOIN workflows w ON w.id=p.workflow_id ORDER BY workflow_id DESC LIMIT 30"
    ).map_err(internal)?;
    let rows = statement.query_map([], |r| Ok(json!({
        "workflow":r.get::<_,i64>(0)?, "title":r.get::<_,String>(1)?
    }))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}

pub async fn status(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>)->ResultApi<Json<Value>> {
    auth(&a,&h)?;
    let rows={let db=a.db.lock().map_err(internal)?;results(&db,id)?};
    let final_recipe = (!a.mock && completed(&rows))
        .then(|| rows[3]["result"].as_str().and_then(|s| recipe(s).ok())).flatten();
    let cues = final_recipe.as_ref().map(|plan| plan.cues.iter().map(|cue| {
        json!({"kind":cue.kind,"start":cue.start,"duration":cue.duration,"gain":cue.gain})
    }).collect::<Vec<_>>());
    Ok(Json(json!({"workflow":id,"turns":rows,"ready_for_owner_review":final_recipe.is_some(),"plan_hash":plan_hash(&rows),"mock":a.mock,
        "cues":cues,"handoff":final_recipe.as_ref().map(|p| &p.handoff)})))
}

// Mix original deterministic, bounded local procedural layers. Never execute model-provided code.
fn mix(r:&Recipe)->Vec<u8> {
    let end=r.cues.iter().map(|c|c.start+c.duration).fold(0.0f32,f32::max);
    let n=(end*RATE as f32).ceil() as usize+1;
    let mut samples=vec![0.0f32;n];
    for c in &r.cues {
        let wave=assets::wav(&c.kind,c.duration,c.seed);
        let offset=(c.start*RATE as f32).floor() as usize;
        for (i,b) in wave[44..].chunks_exact(2).enumerate() {
            if let Some(dst)=samples.get_mut(offset+i) {
                *dst+=i16::from_le_bytes([b[0],b[1]]) as f32/32768.0*c.gain;
            }
        }
    }
    let peak=samples.iter().map(|x|x.abs()).fold(0.0f32,f32::max);
    let scale=if peak>0.85 {0.85/peak}else{1.0};
    let bytes=(n*2) as u32;
    let mut out=Vec::with_capacity(44+n*2);
    out.extend(b"RIFF");out.extend((36+bytes).to_le_bytes());out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());out.extend(1u16.to_le_bytes());out.extend(1u16.to_le_bytes());
    out.extend((RATE as u32).to_le_bytes());out.extend((RATE as u32*2).to_le_bytes());
    out.extend(2u16.to_le_bytes());out.extend(16u16.to_le_bytes());out.extend(b"data");out.extend(bytes.to_le_bytes());
    for s in samples { out.extend(((s*scale*32767.0).round() as i16).to_le_bytes()); }
    out
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval { approved:bool,plan_hash:String }
pub async fn render(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>,Json(input):Json<Approval>)->ResultApi<Json<Value>> {
    auth(&a,&h)?;
    if a.mock || !input.approved { return Err(bad("Live owner approval is required")); }
    let rows={let db=a.db.lock().map_err(internal)?;results(&db,id)?};
    if !completed(&rows) || input.plan_hash!=plan_hash(&rows) { return Err(ApiError(StatusCode::CONFLICT,"Review the completed current discussion first".into())); }
    let r=recipe(rows[3]["result"].as_str().unwrap_or_default()).map_err(bad)?;
    let wave=mix(&r);
    let dir=root().join("generated-sfx");
    fs::create_dir_all(&dir).map_err(internal)?;
    if !within(&dir,&root()) || fs::symlink_metadata(&dir).map_err(internal)?.file_type().is_symlink() {return Err(bad("Unsafe generated audio directory"));}
    let mut nonce=[0u8;8];OsRng.fill_bytes(&mut nonce);
    let path=dir.join(format!("av-{id}-{}.wav",hex::encode(nonce)));
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(internal)?;
    f.write_all(&wave).map_err(internal)?;
    let source = format!("sfx/{}", path.file_name().unwrap_or_default().to_string_lossy());
    f.sync_all().map_err(internal)?;
    generated_assets::record(&a,&source,"sfx-designer",id,&wave)?;
    Ok(Json(json!({"workflow":id,"path":path,"upload_source":source,"format":"WAV PCM mono 22050 Hz","duration":(wave.len()-44) as f64/(RATE*2) as f64,"cue_count":r.cues.len(),"ai_tokens_for_render":0,"uploaded":false,"plan_hash":input.plan_hash})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn discussion_order() {
        let t=turns("Roblox flame");
        assert_eq!(t.iter().map(|x|x.0).collect::<Vec<_>>(),["vfx-designer","sfx-designer","vfx-designer","sfx-designer"]);
        assert_eq!(t[3].2,vec![0,1,2]);assert_eq!(t[2].2,vec![0,1]);
    }
    #[test] fn recipe_and_mix() {
        let s=r#"{"status":"ready","cues":[{"kind":"slash","start":0.1,"duration":0.3,"gain":0.7,"seed":42},{"kind":"impact","start":0.3,"duration":0.4,"gain":0.8,"seed":1}],"handoff":"Sync impact at 0.3s"}"#;
        let r=recipe(s).unwrap();let wav=mix(&r);
        assert_eq!(&wav[..4],b"RIFF");assert_eq!(wav,mix(&r));
        assert!(wav[44..].chunks_exact(2).all(|b|i16::from_le_bytes([b[0],b[1]]).unsigned_abs()<=27852));
        assert!(recipe(&s.replace("\"start\":0.1","\"start\":15.0")).is_err());
        assert!(recipe(&s.replace("\"ready\"","\"needs_revision\"")).is_err());
        assert!(recipe(&s.replace("\"slash\"","\"unsupported\"")).is_err());
    }
}
