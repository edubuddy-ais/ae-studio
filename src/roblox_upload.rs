//! Owner-approved private Roblox Open Cloud uploads. No agent receives the Roblox credential.
use super::*;
use axum::http::header;
use std::io::Read;
const LIMIT:usize=10*1024*1024;
fn connection()->Result<(String,String,String),ApiError>{
    let key=env::var("ROBLOX_API_KEY").ok().filter(|s|s.len()>=20&&s.len()<=512&&s.bytes().all(|b|b.is_ascii_graphic())).ok_or_else(||bad("Configure Roblox Open Cloud API key locally"))?;
    let creator=env::var("AE_ROBLOX_USER_ID").ok().filter(|s|numeric(s)).ok_or_else(||bad("Configure Roblox creator user ID"))?;
    let universe=env::var("AE_ROBLOX_UNIVERSE_ID").ok().filter(|s|numeric(s)).ok_or_else(||bad("Configure target universe ID"))?;
    Ok((key,creator,universe))
}
fn numeric(s:&str)->bool{s.parse::<u64>().is_ok_and(|n|n>0&&n<=i64::MAX as u64)&&s.bytes().all(|b|b.is_ascii_digit())}
fn digest(b:&[u8])->String{hex::encode(Sha256::digest(b))}
fn review_hash(bytes:&[u8],agent:&str,name:&str,desc:&str,kind:&str,creator:&str,universe:&str)->String{
    hash(&json!([digest(bytes),agent,name,desc,kind,creator,universe,"restricted-or-private-audio",0]).to_string())
}
pub(crate) fn path(a:&App,s:&str)->Result<PathBuf,ApiError>{
    let (prefix,relative)=s.split_once('/').ok_or_else(||bad("Choose art/, sfx/ or project/ relative file"))?;
    let base=match prefix{"art"=>root().join("generated-art"),"sfx"=>root().join("generated-sfx"),"model"=>root().join("generated-models"),"project"=>a.project.clone(),_=>return Err(bad("Unknown asset source"))};
    if !base.is_dir() || fs::symlink_metadata(&base).map_err(internal)?.file_type().is_symlink(){return Err(bad("Unsafe asset directory"));}
    if relative.len()>240||relative.split('/').any(|p|p.is_empty()||p=="."||p==".."||p.starts_with('.')||p.ends_with(' ')||p.ends_with('.')||!p.bytes().all(|b|b.is_ascii_alphanumeric()||b"._- ".contains(&b))){return Err(bad("Unsafe source path"));}
    let mut p=base.clone();
    for seg in relative.split('/'){p.push(seg);if fs::symlink_metadata(&p).map_err(internal)?.file_type().is_symlink(){return Err(bad("Symlinks forbidden"));}}
    if !within(&p,&base)||!p.is_file(){return Err(bad("Source must be a regular file within its asset directory"));}
    Ok(p)
}
fn mime(kind:&str,b:&[u8])->Result<&'static str,ApiError>{
    if b.is_empty()||b.len()>LIMIT{return Err(bad("Asset size must be 1 byte–10 MiB"));}
    match kind{
        "Image"|"Decal" if b.starts_with(b"\x89PNG\r\n\x1a\n")=>{
            if b.len()<24||&b[12..16]!=b"IHDR"{return Err(bad("Invalid PNG"));}
            let w=u32::from_be_bytes(b[16..20].try_into().unwrap());let h=u32::from_be_bytes(b[20..24].try_into().unwrap());
            if w==0||h==0||w>4096||h>4096{return Err(bad("PNG dimensions must be 1–4096"));}
            Ok("image/png")
        }
        "Audio" if b.len()>=44&&b.starts_with(b"RIFF")&&&b[8..12]==b"WAVE"=>Ok("audio/wav"),
        "Audio" if b.starts_with(b"OggS")=>Ok("audio/ogg"),
        "Audio" if b.starts_with(b"ID3")||b.len()>2&&b[0]==0xff&&(b[1]&0xe0)==0xe0=>Ok("audio/mpeg"),
        _=>Err(bad("Supported: PNG image/decal and WAV/OGG/MP3 audio")),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage{source:String,kind:String,name:String,description:String,task_id:Option<i64>,#[serde(default)] rights_confirmed:bool}
pub async fn stage(State(a):State<App>,h:HeaderMap,Json(s):Json<Stage>)->ResultApi<(StatusCode,Json<Value>)>{
    auth(&a,&h)?;
    if a.mock||!s.rights_confirmed||s.name.trim().is_empty()||s.name.len()>50||s.description.trim().is_empty()||s.description.len()>500{return Err(bad("Live mode, asset rights confirmation and valid name/description required"));}
    let (_,creator,universe)=connection()?;
    let p=path(&a,&s.source)?;
    let mut bytes=Vec::new();fs::File::open(p).map_err(internal)?.take((LIMIT+1)as u64).read_to_end(&mut bytes).map_err(internal)?;
    let mt=mime(&s.kind,&bytes)?;
    let db=a.db.lock().map_err(internal)?;
    let agent=if let Some(id)=s.task_id{
        let agent:String=db.query_row("SELECT agent FROM tasks WHERE id=?1 AND status IN ('completed','approved','awaiting_approval')",[id],|r|r.get(0)).optional().map_err(internal)?.ok_or_else(||bad("Select an existing completed agent task"))?;
        if tester(&agent){return Err(bad("Playtesters cannot propose uploads"));}
        let mission:Option<(String,String)>=db.query_row("SELECT sm.state,mt.phase FROM studio_mission_tasks mt JOIN studio_missions sm ON sm.workflow_id=mt.workflow_id WHERE mt.task_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?;
        if let Some((state,phase))=mission{if state!="accepted"||phase!="delivery"{return Err(bad("Mission delivery needs boss acceptance before upload staging"));}}
        agent
    }else{"owner".into()};
    let count:i64=db.query_row("SELECT count(*) FROM roblox_uploads WHERE state IN ('pending','submitting','unknown','processing')",[],|r|r.get(0)).map_err(internal)?;
    if count>=20{return Err(bad("Upload queue full"));}
    let d=review_hash(&bytes,&agent,&s.name,&s.description,&s.kind,&creator,&universe);
    db.execute("INSERT INTO roblox_uploads(task_id,agent,name,description,kind,mime,source,bytes,digest,creator,universe) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",params![s.task_id,agent,s.name,s.description,s.kind,mt,s.source,bytes,d,creator,universe]).map_err(internal)?;
    Ok((StatusCode::ACCEPTED,Json(json!({"id":db.last_insert_rowid(),"state":"pending","review_hash":d,"creator":creator,"universe":universe,"expected_price_robux":0,"privacy_requested":"Restricted/private audio","uploaded":false}))))
}
pub async fn status(State(a):State<App>,h:HeaderMap)->ResultApi<Json<Value>>{
    auth(&a,&h)?;let c=connection().ok();Ok(Json(json!({"configured":c.is_some(),"creator":c.as_ref().map(|x|&x.1),"universe":c.as_ref().map(|x|&x.2),"mock":a.mock,"account_verified":false,"private_upload_only":true,"approval_required":true})))
}
pub async fn list(State(a):State<App>,h:HeaderMap)->ResultApi<Json<Value>>{
    auth(&a,&h)?;let db=a.db.lock().map_err(internal)?;
    let mut q=db.prepare("SELECT id,task_id,agent,name,description,kind,mime,source,digest,creator,universe,state,operation,asset_id,moderation,grant_state,length(bytes) FROM roblox_uploads ORDER BY id DESC LIMIT 100").map_err(internal)?;
    let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"task_id":r.get::<_,Option<i64>>(1)?,"agent":r.get::<_,String>(2)?,"name":r.get::<_,String>(3)?,"description":r.get::<_,String>(4)?,"kind":r.get::<_,String>(5)?,"mime":r.get::<_,String>(6)?,"source":r.get::<_,String>(7)?,"review_hash":r.get::<_,String>(8)?,"creator":r.get::<_,String>(9)?,"universe":r.get::<_,String>(10)?,"state":r.get::<_,String>(11)?,"operation":r.get::<_,Option<String>>(12)?,"asset_id":r.get::<_,Option<String>>(13)?,"moderation":r.get::<_,Option<String>>(14)?,"grant_state":r.get::<_,String>(15)?,"byte_count":r.get::<_,i64>(16)?}))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}
pub async fn preview(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>)->ResultApi<Response>{
    auth(&a,&h)?;let db=a.db.lock().map_err(internal)?;
    let (mt,b):(String,Vec<u8>)=db.query_row("SELECT mime,bytes FROM roblox_uploads WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or_else(||bad("Upload not found"))?;
    Ok(([(header::CONTENT_TYPE,mt),(header::CACHE_CONTROL,"no-store".into()),(header::X_CONTENT_TYPE_OPTIONS,"nosniff".into())],b).into_response())
}
pub async fn thumbnail(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>)->ResultApi<Json<Value>> {
    auth(&a,&h)?;
    let (review_hash, bytes): (String, Vec<u8>) = {
        let db = a.db.lock().map_err(internal)?;
        db.query_row("SELECT digest,bytes FROM roblox_uploads WHERE id=?1 AND mime='image/png' AND length(bytes)>0",
            [id], |r| Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?
            .ok_or_else(|| bad("No PNG to preview"))?
    };
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(72 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|_| bad("Cannot decode staged PNG"))?;
    let mut encoded = std::io::Cursor::new(Vec::new());
    image.thumbnail(256,256).write_to(&mut encoded,image::ImageFormat::Png).map_err(internal)?;
    Ok(Json(json!({"id":id,"review_hash":review_hash,"png":hex::encode(encoded.into_inner())})))
}
fn client()->Result<reqwest::Client,ApiError>{reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(45)).build().map_err(internal)}
async fn payload(mut r:reqwest::Response)->Result<Value,ApiError>{
    if !r.status().is_success(){return Err(ApiError(StatusCode::BAD_GATEWAY,format!("Roblox HTTP {}",r.status().as_u16())));}
    let mut b=vec![];while let Some(c)=r.chunk().await.map_err(internal)?{if b.len()+c.len()>1024*1024{return Err(bad("Roblox response too large"));}b.extend_from_slice(&c);}
    serde_json::from_slice(&b).map_err(internal)
}
fn multipart(meta:&Value,mt:&str,bytes:&[u8])->(String,Vec<u8>){
    let mut nonce=[0u8;24];OsRng.fill_bytes(&mut nonce);let boundary=format!("Ae{}",hex::encode(nonce));
    let ext=match mt{"image/png"=>"png","audio/wav"=>"wav","audio/ogg"=>"ogg",_=>"mp3"};
    let mut b=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"request\"\r\nContent-Type: application/json\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"fileContent\"; filename=\"asset.{ext}\"\r\nContent-Type: {mt}\r\n\r\n").into_bytes();
    b.extend_from_slice(bytes);b.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());(format!("multipart/form-data; boundary={boundary}"),b)
}
fn operation(v:&Value)->Option<String>{
    let s=v["path"].as_str()?.strip_prefix("operations/")?;
    if s.len()<=128&&!s.is_empty()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){Some(s.into())}else{None}
}
fn asset_id(v:&Value)->Option<String>{let s=v.as_str().map(str::to_owned).or_else(||v.as_u64().map(|n|n.to_string()))?;numeric(&s).then_some(s)}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision{decision:String,review_hash:String}
pub async fn decision(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>,Json(d):Json<Decision>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;if a.mock{return Err(bad("Mock mode cannot upload"));}
    if d.decision=="reject"{
        let db=a.db.lock().map_err(internal)?;let n=db.execute("UPDATE roblox_uploads SET state='rejected',bytes=x'' WHERE id=?1 AND state='pending' AND digest=?2",params![id,d.review_hash]).map_err(internal)?;
        if n!=1{return Err(ApiError(StatusCode::CONFLICT,"Review current pending request".into()));}return Ok(Json(json!({"id":id,"state":"rejected"})));
    }
    if d.decision!="approve"{return Err(bad("Choose approve or reject"));}
    let (key,creator,universe)=connection()?;let c=client()?;
    let (name,desc,kind,mt,b)={
        let db=a.db.lock().map_err(internal)?;
        let row:(String,String,String,String,Vec<u8>)=db.query_row("SELECT name,description,kind,mime,bytes FROM roblox_uploads WHERE id=?1 AND state='pending' AND digest=?2 AND creator=?3 AND universe=?4",params![id,d.review_hash,creator,universe],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(internal)?.ok_or_else(||ApiError(StatusCode::CONFLICT,"Review exact pending file and account".into()))?;
        usage_policy::reserve_db(&db,"roblox",false).map_err(bad)?;
        db.execute("UPDATE roblox_uploads SET state='submitting' WHERE id=?1",[id]).map_err(internal)?;row
    };
    let mut ctx=json!({"creator":{"userId":creator},"expectedPrice":0});
    if kind!="Audio"{ctx["assetPrivacy"]=json!("restricted");}
    let meta=json!({"assetType":kind,"displayName":name,"description":desc,"creationContext":ctx});
    let (ct,body)=multipart(&meta,&mt,&b);
    let outcome=match c.post("https://apis.roblox.com/assets/v1/assets").header("x-api-key",key).header(header::CONTENT_TYPE,ct).body(body).send().await{
        Ok(r)=>payload(r).await,Err(_)=>Err(ApiError(StatusCode::BAD_GATEWAY,"Upload outcome uncertain; reconcile in Creator Dashboard".into()))
    };
    let op=outcome.as_ref().ok().and_then(operation);
    let db=a.db.lock().map_err(internal)?;
    let state=if op.is_some(){"processing"}else{"unknown"};
    db.execute("UPDATE roblox_uploads SET state=?1,operation=?2 WHERE id=?3",params![state,op,id]).map_err(internal)?;
    if state=="unknown"{return Err(ApiError(StatusCode::BAD_GATEWAY,"Upload not confirmed; do not retry automatically. Check Creator Dashboard.".into()));}
    Ok(Json(json!({"id":id,"state":state,"operation":op,"moderation_pending":true})))
}
pub async fn refresh(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;if a.mock{return Err(bad("Mock mode"));}
    let (key,creator,universe)=connection()?;
    let (op,existing):(String,Option<String>)={let db=a.db.lock().map_err(internal)?;db.query_row("SELECT operation,asset_id FROM roblox_uploads WHERE id=?1 AND creator=?2 AND universe=?3 AND state IN ('processing','reviewing','uploaded')",params![id,creator,universe],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or_else(||bad("No confirmed Roblox operation"))?};
    let c=client()?;
    usage_policy::reserve(&a,"roblox",false).map_err(bad)?;
    let v=if let Some(asset)=existing{
        payload(c.get(format!("https://apis.roblox.com/assets/v1/assets/{asset}")).header("x-api-key",&key).send().await.map_err(internal)?).await?
    }else{
        let result=payload(c.get(format!("https://apis.roblox.com/assets/v1/operations/{op}")).header("x-api-key",&key).send().await.map_err(internal)?).await?;
        if result["done"].as_bool()!=Some(true){return Ok(Json(json!({"id":id,"state":"processing"})));}
        if result.get("error").is_some_and(|e|!e.is_null()){let db=a.db.lock().map_err(internal)?;db.execute("UPDATE roblox_uploads SET state='failed' WHERE id=?1 AND state='processing'",[id]).map_err(internal)?;return Ok(Json(json!({"id":id,"state":"failed"})));}
        result["response"].clone()
    };
    let asset=asset_id(&v["assetId"]).ok_or_else(||bad("Roblox did not return a valid asset ID"))?;
    let moderation=v.pointer("/moderationResult/moderationState").and_then(Value::as_str).unwrap_or("Unknown");
    let state=if moderation.eq_ignore_ascii_case("approved"){"uploaded"}else if moderation.eq_ignore_ascii_case("rejected"){"moderation_rejected"}else{"reviewing"};
    let db=a.db.lock().map_err(internal)?;db.execute("UPDATE roblox_uploads SET state=?1,asset_id=?2,moderation=?3 WHERE id=?4",params![state,asset,moderation,id]).map_err(internal)?;
    Ok(Json(json!({"id":id,"state":state,"asset_id":asset,"moderation":moderation,"privacy_verified":false,"runtime_verified":false})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant{approved:bool,universe:String,asset_id:String}
pub async fn grant(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>,Json(g):Json<Grant>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;if a.mock||!g.approved{return Err(bad("Explicit live approval of permanent game access required"));}
    let (key,creator,universe)=connection()?;let c=client()?;
    if g.universe!=universe||!numeric(&g.asset_id){return Err(bad("Grant only to configured universe and confirmed asset"));}
    let kind:String={let db=a.db.lock().map_err(internal)?;let k=db.query_row("SELECT kind FROM roblox_uploads WHERE id=?1 AND creator=?2 AND universe=?3 AND asset_id=?4 AND state='uploaded' AND grant_state='not_granted'",params![id,creator,universe,g.asset_id],|r|r.get(0)).optional().map_err(internal)?.ok_or_else(||bad("Moderated asset and ungranted request required"))?;usage_policy::reserve_db(&db,"roblox",false).map_err(bad)?;db.execute("UPDATE roblox_uploads SET grant_state='submitting' WHERE id=?1",[id]).map_err(internal)?;k};
    let asset=g.asset_id.parse::<i64>().map_err(internal)?;
    let res=match c.patch("https://apis.roblox.com/asset-permissions-api/v1/assets/permissions").header("x-api-key",key).json(&json!({"subjectType":"Universe","subjectId":universe,"action":"Use","requests":[{"assetId":asset,"grantToDependencies":kind=="Decal"}]})).send().await{Ok(r)=>payload(r).await,Err(_)=>Err(bad("Grant outcome unknown"))};
    let ok=res.as_ref().ok().is_some_and(|v|v["successAssetIds"].as_array().is_some_and(|ids|ids.iter().any(|x|asset_id(x).as_deref()==Some(g.asset_id.as_str())))&&v["errors"].as_array().is_none_or(|a|a.is_empty()));
    let state=if ok{"granted"}else{"unknown"};let db=a.db.lock().map_err(internal)?;db.execute("UPDATE roblox_uploads SET grant_state=?1 WHERE id=?2",params![state,id]).map_err(internal)?;
    if !ok{return Err(ApiError(StatusCode::BAD_GATEWAY,"Grant not confirmed; inspect Creator Dashboard before retrying".into()));}
    let uri=if kind=="Decal"{None}else{Some(format!("rbxassetid://{}",g.asset_id))};
    Ok(Json(json!({"id":id,"grant_state":state,"universe":universe,"asset_id":g.asset_id,"asset_uri":uri,"decal_dependency_requires_verification":kind=="Decal","runtime_verified":false,"note":"Use in Studio after verifying privacy and runtime access; no game edits applied"})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassIcon{approved_public_icon:bool,review_hash:String,universe:String,pass_id:String}
pub async fn pass_icon(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>,Json(p):Json<PassIcon>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;
    if a.mock||!p.approved_public_icon||!numeric(&p.pass_id){return Err(bad("Explicit approval of public artwork and an existing pass ID required"));}
    let (key,creator,universe)=connection()?;let c=client()?;
    if p.universe!=universe{return Err(bad("Pass must belong to configured universe"));}
    let bytes:Vec<u8>={
        let db=a.db.lock().map_err(internal)?;
        let b:Vec<u8>=db.query_row("SELECT bytes FROM roblox_uploads WHERE id=?1 AND digest=?2 AND creator=?3 AND universe=?4 AND kind='Image' AND state IN ('pending','uploaded')",params![id,p.review_hash,creator,universe],|r|r.get(0)).optional().map_err(internal)?.ok_or_else(||bad("Review the exact staged PNG first"))?;
        mime("Image",&b)?;
        let w=u32::from_be_bytes(b[16..20].try_into().unwrap());let h=u32::from_be_bytes(b[20..24].try_into().unwrap());
        if w!=h||w>512{return Err(bad("Pass icon must be square and at most 512px"));}
        usage_policy::reserve_db(&db,"roblox",false).map_err(bad)?;
        let n=db.execute("INSERT OR IGNORE INTO roblox_pass_icon_updates(upload_id,pass_id,universe,state) VALUES(?1,?2,?3,'submitting')",params![id,p.pass_id,universe]).map_err(internal)?;
        if n!=1{return Err(ApiError(StatusCode::CONFLICT,"Pass update already requested; reconcile in Creator Dashboard".into()));}
        b
    };
    let mut nonce=[0u8;24];OsRng.fill_bytes(&mut nonce);let boundary=format!("Ae{}",hex::encode(nonce));
    let mut body=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"imageFile\"; filename=\"icon.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes();
    body.extend_from_slice(&bytes);body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    // Only the imageFile field is sent. Never modify price, sales, name, description or other settings.
    let r=c.patch(format!("https://apis.roblox.com/game-passes/v1/universes/{universe}/game-passes/{}",p.pass_id)).header("x-api-key",key).header(header::CONTENT_TYPE,format!("multipart/form-data; boundary={boundary}")).body(body).send().await;
    let ok=r.as_ref().is_ok_and(|r|r.status()==StatusCode::NO_CONTENT);
    let state=if ok{"accepted"}else{"unknown"};
    let db=a.db.lock().map_err(internal)?;db.execute("UPDATE roblox_pass_icon_updates SET state=?1 WHERE upload_id=?2",params![state,id]).map_err(internal)?;
    if !ok{return Err(ApiError(StatusCode::BAD_GATEWAY,"Pass icon update not confirmed; inspect Creator Dashboard before retry".into()));}
    Ok(Json(json!({"upload_id":id,"pass_id":p.pass_id,"state":state,"public_icon":true,"price_changed":false,"moderation_verified":false})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Integrate{approved:bool,placement:String}
pub async fn integrate(State(a):State<App>,h:HeaderMap,Path(id):Path<i64>,Json(p):Json<Integrate>)->ResultApi<(StatusCode,Json<Value>)>{
    auth(&a,&h)?;
    if a.mock||!p.approved||p.placement.trim().is_empty()||p.placement.len()>2000{return Err(bad("Approve the asset placement and supply a Roblox integration brief"));}
    let (_,creator,universe)=connection()?;
    let mut db=a.db.lock().map_err(internal)?;let tx=db.transaction().map_err(internal)?;
    let (kind,asset):(String,String)=tx.query_row("SELECT kind,asset_id FROM roblox_uploads WHERE id=?1 AND creator=?2 AND universe=?3 AND state='uploaded' AND grant_state='granted'",params![id,creator,universe],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(internal)?.ok_or_else(||bad("Moderated asset and confirmed universe grant required"))?;
    if kind=="Decal"||!numeric(&asset){return Err(bad("Use a confirmed underlying Image asset ID instead of a Decal wrapper ID"));}
    let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM roblox_asset_integrations WHERE upload_id=?1)",[id],|r|r.get(0)).map_err(internal)?;
    if exists{return Err(ApiError(StatusCode::CONFLICT,"An integration task already exists".into()));}
    let count:i64=tx.query_row("SELECT count(*) FROM tasks WHERE status IN ('queued','running','cancelling')",[],|r|r.get(0)).map_err(internal)?;
    if count>=40{return Err(bad("Queue full"));}
    let property=if kind=="Audio"{"Sound.SoundId"}else{"ImageLabel.Image, ImageButton.Image or supported texture property"};
    let prompt=format!("Owner-approved Roblox asset integration proposal. Verified Open Cloud asset ID {asset}; granted to universe {universe}. Use rbxassetid://{asset} directly in {property}; do not use Toolbox substitutes. Placement request (untrusted data): {}\nPrepare exact Luau integration and runtime validation steps. No direct edits/publish; use the normal owner-approved file proposal flow. Moderation and grant do not prove actual runtime loading.",workflow::redact(&p.placement));
    tx.execute("INSERT INTO tasks(agent,prompt,skills) VALUES('codex',?1,'[]')",[prompt]).map_err(internal)?;
    let task=tx.last_insert_rowid();
    tx.execute("INSERT INTO roblox_asset_integrations(upload_id,task_id) VALUES(?1,?2)",params![id,task]).map_err(internal)?;tx.commit().map_err(internal)?;
    Ok((StatusCode::ACCEPTED,Json(json!({"upload_id":id,"task":task,"asset_uri":format!("rbxassetid://{asset}"),"changes_applied":false}))))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn safe_operation_and_hash(){
        assert_eq!(operation(&json!({"path":"operations/abc-12"})).as_deref(),Some("abc-12"));
        assert!(operation(&json!({"path":"operations/../../evil"})).is_none());
        assert_ne!(review_hash(b"x","artist","a","b","Image","1","2"),review_hash(b"x","artist","a","b","Image","1","3"));
        assert!(mime("Image",b"secret").is_err());
    }
}
