//! Persistent owner-controlled model selection and local request limits.
use super::*;
use serde::Serialize;
use std::collections::BTreeMap;
const IDS:[&str;7]=["claude","codex","gemini","openrouter","freellmapi","tavily","roblox"];
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lead{pub model:String,pub effort:String}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caps{pub daily:i64,pub monthly:i64}
#[derive(Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{#[serde(default)] specialist_cli:Option<String>,claude:Lead,codex:Lead,global_daily:i64,caps:BTreeMap<String,Caps>}
fn defaults()->Policy{
    let mut caps=BTreeMap::new();
    for id in IDS{
        let (daily,monthly)=match id{"tavily"=>(10,250),"roblox"=>(20,300),"openrouter"=>(50,1500),_=>(20,600)};
        caps.insert(id.into(),Caps{daily,monthly});
    }
    let lead=Lead{model:String::new(),effort:"default".into()};
    Policy{specialist_cli:Some("auto".into()),claude:lead.clone(),codex:lead,global_daily:env::var("NEXUS_DAILY_REQUESTS").ok().and_then(|s|s.parse::<i64>().ok()).unwrap_or(20).clamp(1,200),caps}
}
pub(crate) fn valid_model(s:&str)->bool{
    s.is_empty()||(s.len()<=160&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"-_.:/".contains(&b))&&!s.contains(".."))
}
fn validate(p:&Policy)->Result<(),String>{
    if p.specialist_cli.as_deref().is_some_and(|id|!matches!(id,"claude"|"codex"|"auto")){return Err("Choose an existing CLI connection".into());}
    if !valid_model(&p.claude.model)||!valid_model(&p.codex.model){return Err("Use a valid CLI model ID or blank for default".into());}
    if !["default","low","medium","high","max"].contains(&p.claude.effort.as_str())||!["default","minimal","low","medium","high","xhigh"].contains(&p.codex.effort.as_str()){return Err("Invalid CLI thinking effort".into());}
    if !(0..=2000).contains(&p.global_daily)||p.caps.len()!=IDS.len(){return Err("Invalid total cap or provider list".into());}
    for id in IDS{let c=p.caps.get(id).ok_or("Missing provider cap")?;if !(0..=2000).contains(&c.daily)||!(0..=60000).contains(&c.monthly){return Err("Invalid provider cap".into());}}
    Ok(())
}
fn load(db:&Connection)->Result<Policy,String>{
    let s:Option<String>=db.query_row("SELECT value FROM settings WHERE name='ai_usage_policy'",[],|r|r.get(0)).optional().map_err(|_|"Could not load AI settings")?;
    match s{None=>Ok(defaults()),Some(s)=>{let mut p:Policy=serde_json::from_str(&s).map_err(|_|"Stored AI settings invalid")?;p.caps.remove("groq");validate(&p)?;Ok(p)}}
}
pub fn specialist_cli(a:&App)->Result<Option<String>,String>{
    let choice = {
        let db = a.db.lock().map_err(|_| "Database lock")?;
        load(&db)?.specialist_cli
    };
    if choice.as_deref() != Some("auto") {
        return Ok(choice);
    }
    // Keep an existing owner's reviewer route, including a disconnected selection.
    if providers::selected_reviewer(a).is_some() || free_config().is_ok() {
        return Ok(None);
    }
    let mut enabled = None;
    for id in ["claude", "codex"] {
        if providers::cli_enabled(a, id) {
            enabled.get_or_insert_with(|| id.to_owned());
            if matches!(cli_accounts::view(a, id)["state"].as_str(), Some("signed_in" | "connected"))
                && eligible(a, id)?
            {
                return Ok(Some(id.to_owned()));
            }
        }
    }
    // Retain the connected route when its quota or transport failed. An
    // unrelated gateway must not replace it in the middle of the mission.
    Ok(enabled)
}
pub fn lead(a:&App,id:&str)->Result<Lead,String>{
    let db=a.db.lock().map_err(|_|"Database lock")?;let p=load(&db)?;
    match id{"claude"=>Ok(p.claude),"codex"=>Ok(p.codex),_=>Err("Unknown lead CLI".into())}
}
pub fn caps(db:&Connection,id:&str)->Result<Caps,String>{load(db)?.caps.remove(id).ok_or("Unknown provider".into())}
fn counts(db:&Connection,id:&str)->Result<(i64,i64),String>{
    let sql=if id=="tavily"{"SELECT coalesce(sum(CASE WHEN day=date('now') THEN requests ELSE 0 END),0),coalesce(sum(requests),0) FROM research_usage WHERE day>=date('now','start of month') AND ?1='tavily'"}else{"SELECT coalesce(sum(CASE WHEN day=date('now') THEN requests ELSE 0 END),0),coalesce(sum(requests),0) FROM usage WHERE provider=?1 AND day>=date('now','start of month')"};
    db.query_row(sql,[id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"Usage read failed".into())
}
fn check(db:&Connection,id:&str,inference:bool)->Result<bool,String>{
    let p=load(db)?;let c=p.caps.get(id).ok_or("Unknown provider")?;
    let (day,month)=counts(db,id)?;
    if day>=c.daily||month>=c.monthly{return Ok(false);}
    if inference{
        let total:i64=db.query_row("SELECT coalesce(sum(requests),0) FROM usage WHERE day=date('now') AND provider!='roblox'",[],|r|r.get(0)).map_err(|_|"Usage read failed")?;
        if total>=p.global_daily{return Ok(false);}
    }
    Ok(true)
}
pub fn eligible(a:&App,id:&str)->Result<bool,String>{let db=a.db.lock().map_err(|_|"Database lock")?;check(&db,id,true)}
pub fn reserve_db(db:&Connection,id:&str,inference:bool)->Result<(),String>{
    if id=="tavily"{return Err("Use separate Tavily search reservation".into());}
    if !check(db,id,inference)?{return Err(format!("{id} local request budget exhausted or disabled"));}
    db.execute("INSERT INTO usage(day,provider,requests) VALUES(date('now'),?1,1) ON CONFLICT(day,provider) DO UPDATE SET requests=requests+1",[id]).map_err(|_|"Usage reservation failed")?;Ok(())
}
pub fn reserve(a:&App,id:&str,inference:bool)->Result<(),String>{
    let db=a.db.lock().map_err(|_|"Database lock")?;reserve_db(&db,id,inference)
}
fn view(db:&Connection)->Result<Value,String>{
    let policy=load(db)?;
    let mut used=BTreeMap::new();
    for id in IDS{let (d,m)=counts(db,id)?;used.insert(id,json!({"daily":d,"monthly":m}));}
    Ok(json!({"policy":policy,"used":used,"reset_timezone":"UTC","limits_are_local_attempts":true,"provider_quota_verified":false}))
}
pub async fn status(State(a):State<App>,h:HeaderMap)->ResultApi<Json<Value>>{
    auth(&a,&h)?;let db=a.db.lock().map_err(internal)?;Ok(Json(view(&db).map_err(internal)?))
}
pub async fn save(State(a):State<App>,h:HeaderMap,Json(p):Json<Policy>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;validate(&p).map_err(bad)?;
    let db=a.db.lock().map_err(internal)?;
    db.execute("INSERT INTO settings(name,value) VALUES('ai_usage_policy',?1) ON CONFLICT(name) DO UPDATE SET value=excluded.value",[serde_json::to_string(&p).map_err(internal)?]).map_err(internal)?;
    Ok(Json(view(&db).map_err(internal)?))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn validation(){
        let mut p=defaults();assert!(validate(&p).is_ok());p.claude.model="--unsafe".into();assert!(validate(&p).is_err());
        p.claude.model="sonnet".into();p.codex.effort="xhigh".into();assert!(validate(&p).is_ok());
    }
    #[test]
    fn stored_caps_survive_route_retirement() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE settings(name TEXT PRIMARY KEY,value TEXT NOT NULL)").unwrap();
        let mut old = defaults();
        old.specialist_cli = None;
        old.global_daily = 7;
        old.caps.insert("groq".into(), Caps { daily: 1, monthly: 2 });
        old.caps.get_mut("codex").unwrap().daily = 0;
        db.execute("INSERT INTO settings VALUES('ai_usage_policy',?1)", [serde_json::to_string(&old).unwrap()]).unwrap();
        let migrated = load(&db).unwrap();
        assert_eq!(migrated.global_daily, 7);
        assert_eq!(migrated.caps["codex"].daily, 0);
        assert!(migrated.specialist_cli.is_none());
        assert!(!migrated.caps.contains_key("groq"));
    }
    #[test]fn budget_blocks_after_reservation(){
        let db=Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE settings(name TEXT PRIMARY KEY,value TEXT NOT NULL);CREATE TABLE usage(day TEXT NOT NULL,provider TEXT NOT NULL,requests INTEGER NOT NULL,PRIMARY KEY(day,provider));").unwrap();
        let mut p=defaults();p.global_daily=10;p.caps.insert("claude".into(),Caps{daily:1,monthly:10});
        db.execute("INSERT INTO settings VALUES('ai_usage_policy',?1)",[serde_json::to_string(&p).unwrap()]).unwrap();
        assert!(reserve_db(&db,"claude",true).is_ok());assert!(reserve_db(&db,"claude",true).is_err());
        assert!(reserve_db(&db,"openrouter",true).is_ok());assert_eq!(counts(&db,"claude").unwrap(),(1,1));
    }
}
