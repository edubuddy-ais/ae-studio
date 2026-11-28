use super::*;

const HANDBOOKS: &str = include_str!("../knowledge/academy/handbooks.md");

pub(crate) struct Handbook {
    pub agent: String,
    pub text: &'static str,
    pub revision: String,
}

pub(crate) fn lookup(agent: &str) -> Result<Handbook, String> {
    let entry = HANDBOOKS
        .split("\n## ")
        .skip(1)
        .filter_map(|section| section.split_once('\n'))
        .find_map(|(id, text)| (id == agent).then_some(text.trim()))
        .filter(|text| !text.is_empty() && text.len() <= 1200)
        .ok_or_else(|| format!("Ae Studio Academy handbook missing for {agent}"))?;
    Ok(Handbook {
        agent: agent.to_owned(),
        revision: hash(entry),
        text: entry,
    })
}

pub(crate) async fn get(
    State(a): State<App>,
    h: HeaderMap,
    Path(agent): Path<String>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let assignment = profiles::assignment(&a, &agent).map_err(bad)?;
    let handbook = lookup(&assignment.lead).map_err(internal)?;
    Ok(Json(json!({
        "agent": agent, "handbook": handbook.agent, "revision": handbook.revision,
        "text": handbook.text
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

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
