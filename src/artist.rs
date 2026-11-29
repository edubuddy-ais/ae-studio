//! Original bounded procedural art, designed by Artist and rendered locally after approval.
use super::*;
use image::{Rgba,RgbaImage};
use std::io::Write;
use serde::Serialize;
pub(crate) const SPEC:&str=r#"Return ONLY JSON {"background":[18,23,36,255],"shapes":[{"kind":"circle","x":256,"y":256,"w":360,"h":360,"color":[200,50,80,255]}],"handoff":"design intent and placement"}. Canvas is 512x512; 1–24 shapes in back-to-front order, kinds circle (ellipse), rect, diamond, triangle. x/y are center coordinates 0..512, w/h are size 1..512, RGBA 0..255. Use transparency as needed. For game-pass icon keep important art inside the central circle; no text or external assets. This is procedural icon art, not photorealistic generation."#;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brief {brief:String}
pub async fn plan(State(a):State<App>,h:HeaderMap,Json(b):Json<Brief>)->ResultApi<(StatusCode,Json<Value>)>{
    auth(&a,&h)?;
    if b.brief.trim().is_empty()||b.brief.len()>3000{return Err(bad("Provide an art brief of at most 3000 bytes"));}
    let id=enqueue(&a,&NewTask{agent:"artist".into(),prompt:format!("Design original Roblox UI graphic, decal or game-pass image. {SPEC}\nBrief: {}",workflow::redact(&b.brief)),skills:vec![]})?;
    Ok((StatusCode::ACCEPTED,Json(json!({"task":id,"renderer":"procedural PNG","approval_required":true}))))
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Shape{kind:String,x:f32,y:f32,w:f32,h:f32,color:[u8;4]}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe{background:[u8;4],shapes:Vec<Shape>,handoff:String}
fn parse(s:&str)->Result<Recipe,String>{
    let mut s=providers::response_body(s);
    let fence=char::from(96).to_string().repeat(3);
    if let Some(v)=s.strip_prefix(&format!("{fence}json\n")){s=v.strip_suffix(&fence).ok_or("Invalid art recipe fence")?.trim();}
    let r:Recipe=serde_json::from_str(s).map_err(|_|"Invalid art recipe JSON")?;
    if r.shapes.is_empty()||r.shapes.len()>24||r.handoff.len()>3000{return Err("Invalid shape count or handoff".into());}
    for a in &r.shapes {
        if !["circle","rect","diamond","triangle"].contains(&a.kind.as_str())||![a.x,a.y,a.w,a.h].iter().all(|v|v.is_finite())||!(0.0..=512.0).contains(&a.x)||!(0.0..=512.0).contains(&a.y)||!(1.0..=512.0).contains(&a.w)||!(1.0..=512.0).contains(&a.h){return Err("Invalid shape".into());}
    }
    Ok(r)
}
pub async fn review(State(a): State<App>, h: HeaderMap, Path(id): Path<i64>) -> ResultApi<Json<Value>> {
    auth(&a,&h)?;
    let db = a.db.lock().map_err(internal)?;
    let (status, result): (String, Option<String>) = db.query_row(
        "SELECT status,result FROM tasks WHERE id=?1 AND agent='artist'",
        [id], |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional().map_err(internal)?.ok_or_else(|| bad("Artist task not found"))?;
    let mut view = json!({"task":id,"status":status,"ready":false,"mock":a.mock});
    if let Some(result) = result {
        if status == "completed" && !a.mock {
            match parse(&result) {
                Ok(recipe) => {
                    view["handoff"] = json!(recipe.handoff);
                    view["shapes"] = json!(recipe.shapes);
                    view["background"] = json!(recipe.background);
                    view["result_hash"] = json!(hash(&result));
                    view["ready"] = json!(studio_company::allow_proposal(&db, id).is_ok());
                }
                Err(error) => view["detail"] = json!(error),
            }
        } else {
            view["detail"] = json!(result);
        }
    }
    Ok(Json(view))
}
fn render_image(r:&Recipe)->RgbaImage{
    let mut img=RgbaImage::from_pixel(512,512,Rgba(r.background));
    for s in &r.shapes {
        let x0=(s.x-s.w/2.0).floor().max(0.0) as u32;let x1=(s.x+s.w/2.0).ceil().min(512.0) as u32;
        let y0=(s.y-s.h/2.0).floor().max(0.0) as u32;let y1=(s.y+s.h/2.0).ceil().min(512.0) as u32;
        for y in y0..y1{for x in x0..x1{
            let dx=(x as f32+0.5-s.x)/(s.w/2.0);let dy=(y as f32+0.5-s.y)/(s.h/2.0);
            let inside=match s.kind.as_str(){"circle"=>dx*dx+dy*dy<=1.0,"diamond"=>dx.abs()+dy.abs()<=1.0,"triangle"=>dy.abs()<=1.0&&dx.abs()<=(dy+1.0)*0.5,_=>dx.abs()<=1.0&&dy.abs()<=1.0};
            if !inside{continue;}
            let p=img.get_pixel_mut(x,y);let a=s.color[3] as f32/255.0;let b=p[3] as f32/255.0;let o=a+b*(1.0-a);
            if o>0.0{for c in 0..3{p[c]=((s.color[c] as f32*a+p[c] as f32*b*(1.0-a))/o).round() as u8;}p[3]=(o*255.0).round() as u8;}
        }}
    }
    img
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Render{task_id:i64,approved:bool,result_hash:String}
pub async fn render(State(a):State<App>,h:HeaderMap,Json(r):Json<Render>)->ResultApi<Json<Value>>{
    auth(&a,&h)?;
    if a.mock||!r.approved{return Err(bad("Live owner approval required"));}
    let s:String={let db=a.db.lock().map_err(internal)?;studio_company::allow_proposal(&db,r.task_id)?;db.query_row("SELECT result FROM tasks WHERE id=?1 AND agent='artist' AND status='completed'",[r.task_id],|row|row.get(0)).optional().map_err(internal)?.ok_or_else(||bad("Completed artist task required"))?};
    if hash(&s)!=r.result_hash{return Err(ApiError(StatusCode::CONFLICT,"Artist result changed; review again".into()));}
    let recipe=parse(&s).map_err(bad)?;
    let image=render_image(&recipe);let mut buf=std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image).write_to(&mut buf,image::ImageFormat::Png).map_err(internal)?;
    let dir=root().join("generated-art");fs::create_dir_all(&dir).map_err(internal)?;
    if !within(&dir,&root())||fs::symlink_metadata(&dir).map_err(internal)?.file_type().is_symlink(){return Err(bad("Unsafe art directory"));}
    let mut nonce=[0u8;8];OsRng.fill_bytes(&mut nonce);let filename=format!("art-{}-{}.png",r.task_id,hex::encode(nonce));
    let path=dir.join(&filename);let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(internal)?;f.write_all(buf.get_ref()).map_err(internal)?;
    f.sync_all().map_err(internal)?;
    generated_assets::record(&a,&format!("art/{filename}"),"artist",r.task_id,buf.get_ref())?;
    Ok(Json(json!({"path":path,"upload_source":format!("art/{filename}"),"width":512,"height":512,"uploaded":false,"render_tokens":0,"handoff":recipe.handoff})))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn recipe_render(){
        let r=parse(r#"{"background":[0,0,0,0],"shapes":[{"kind":"diamond","x":256,"y":256,"w":200,"h":200,"color":[255,0,0,255]}],"handoff":"icon"}"#).unwrap();
        let p=render_image(&r);assert_eq!(p.get_pixel(256,256).0,[255,0,0,255]);assert_eq!(p.get_pixel(0,0).0,[0,0,0,0]);
    }
}

pub async fn thumbnail(State(a): State<App>, h: HeaderMap, Path(id): Path<i64>) -> ResultApi<Json<Value>> {
    auth(&a,&h)?;
    if a.mock {return Err(bad("Artwork preview requires a live workspace"));}
    let result:String={
        let db=a.db.lock().map_err(internal)?;
        db.query_row("SELECT result FROM tasks WHERE id=?1 AND agent='artist' AND status='completed'",[id],|row|row.get(0))
            .optional().map_err(internal)?.ok_or_else(||bad("Completed Artist recipe required"))?
    };
    let revision=hash(&result);
    let recipe=parse(&result).map_err(bad)?;
    let png=tokio::task::spawn_blocking(move||{
        let thumb=image::imageops::thumbnail(&render_image(&recipe),160,160);
        let mut output=std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(thumb).write_to(&mut output,image::ImageFormat::Png)?;
        Ok::<_,image::ImageError>(output.into_inner())
    }).await.map_err(internal)?.map_err(internal)?;
    Ok(Json(json!({"task":id,"result_hash":revision,"png":hex::encode(png)})))
}
