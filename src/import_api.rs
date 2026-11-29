use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    receipt: local_imports::Receipt,
    destination: String,
    #[serde(default)]
    allow_vault_retrieval: bool,
}

pub async fn save(
    State(a): State<App>,
    h: HeaderMap,
    Json(request): Json<Save>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let _lease = tools_guard::InternalLease::acquire(&a)?;
    tokio::task::spawn_blocking(move || {
        let _lease = _lease;
        let source =
            local_imports::resolve(&root(), &request.receipt).map_err(|e| bad(e.to_string()))?;
        match request.destination.as_str() {
            "vault" if !request.allow_vault_retrieval => Err(bad(
                "Confirm that AI employees may retrieve notes from this shared vault import",
            )),
            "vault" if local_imports::ext(&request.receipt.name) == "zip" => {
                local_imports::inspect(&source, &request.receipt.name)
                    .map_err(|e| bad(e.to_string()))?;
                let notes = local_imports::extract_vault(&source, &a.vault, &request.receipt.id)
                    .map_err(|e| bad(e.to_string()))?;
                Ok(Json(json!({"destination":"vault","notes":notes})))
            }
            "extract" if local_imports::ext(&request.receipt.name) == "zip" => {
                local_imports::inspect(&source, &request.receipt.name).map_err(|e| bad(e.to_string()))?;
                let entries = local_imports::extract_project(&source, &a.project, &request.receipt.id)
                    .map_err(|e| bad(e.to_string()))?;
                Ok(Json(json!({"destination":"extract","entries":entries,"path":format!("Imported-{}", request.receipt.id)})))
            }
            "project" => {
                let name = &request.receipt.name;
                local_imports::inspect(&source, name).map_err(|e| bad(e.to_string()))?;
                let target = assets::project_path(&a, name)?;
                local_imports::save_copy(&source, &target, &request.receipt)
                    .map_err(|e| bad(e.to_string()))?;
                Ok(Json(json!({"destination":"project","path":name})))
            }
            _ => Err(bad(
                "Select the project library or import a ZIP of notes into the vault",
            )),
        }
    })
    .await
    .map_err(internal)?
}
