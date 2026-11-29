use super::*;

const HANDBOOKS: &str = include_str!("../knowledge/academy/handbooks.md");

pub(crate) struct Handbook {
    pub agent: String,
    pub text: String,
    pub source: String,
    pub revision: String,
}

pub(crate) fn lookup(agent: &str) -> Result<Handbook, String> {
    let entry = embedded_entry(HANDBOOKS, agent)
        .ok_or_else(|| format!("Ae Studio Academy handbook missing for {agent}"))?;
    Ok(Handbook {
        agent: agent.to_owned(),
        revision: hash(&entry),
        text: entry,
        source: "embedded:knowledge/academy/handbooks.md".into(),
    })
}

fn embedded_entry(markdown: &str, agent: &str) -> Option<String> {
    let mut lines = markdown.lines();
    lines.find(|line| line.strip_prefix("## ") == Some(agent))?;
    let body = lines
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n");
    let text = body.trim();
    (!text.is_empty() && text.len() <= 1200).then(|| text.to_owned())
}

pub(crate) fn retrieve(a: &App, agent: &str) -> Result<Handbook, String> {
    if !valid_id(agent) {
        return Err("Invalid Academy agent ID".into());
    }
    let root = a
        .vault
        .canonicalize()
        .map_err(|_| "Academy vault unavailable")?;
    let folder = env::var_os("AE_ACADEMY_FOLDER")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("Ae Studio Academy"));
    if !folder
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return Err("Academy folder must be relative to the vault".into());
    }
    for subfolder in ["Handbooks", "Agent Handbooks", ""] {
        let relative = folder.join(subfolder).join(format!("{agent}.md"));
        let source = root.join(&relative);
        let resolved = match source.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("Cannot resolve Academy handbook".into()),
        };
        if !resolved.starts_with(&root) {
            return Err("Academy handbook escapes the vault".into());
        }
        let content = read_small(&source, 128 * 1024)
            .filter(|s| !s.trim().is_empty())
            .ok_or("Academy handbook must be nonempty UTF-8 and at most 128 KiB")?;
        return Ok(Handbook {
            agent: agent.into(),
            revision: hash(&content),
            text: chars(&providers::redact(a, content), 4800),
            source: relative.to_string_lossy().replace('\\', "/"),
        });
    }
    lookup(agent)
}

pub(crate) async fn get(
    State(a): State<App>,
    h: HeaderMap,
    Path(agent): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let assignment = profiles::assignment(&a, &agent).map_err(bad)?;
    let handbook = retrieve(&a, &assignment.lead).map_err(internal)?;
    Ok(Json(json!({
        "agent": agent, "handbook": handbook.agent, "revision": handbook.revision,
        "text": handbook.text, "source": handbook.source
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_checkout_preserves_handbook_content_and_revision() {
        // A Windows checkout may already contain CRLF. Build both fixtures
        // from the same LF baseline so conversion never introduces CRCRLF.
        let unix = HANDBOOKS.replace("\r\n", "\n");
        let windows = unix.replace('\n', "\r\n");
        for (agent, _, _) in AGENTS {
            let handbook = lookup(agent).unwrap();
            for markdown in [&unix, &windows] {
                let entry = embedded_entry(markdown, agent).unwrap();
                assert_eq!(entry, handbook.text, "handbook body for {agent}");
                assert_eq!(hash(&entry), handbook.revision, "revision for {agent}");
            }
        }
    }

    #[test]
    fn every_builtin_has_distinct_bounded_guidance() {
        let revisions: std::collections::HashSet<_> = AGENTS
            .iter()
            .map(|(agent, _, _)| lookup(agent).unwrap().revision)
            .collect();
        assert_eq!(revisions.len(), AGENTS.len());
        assert!(lookup("missing").is_err());
    }
}
