//! Ten on-demand Roblox specialist roles; advisory only, using existing provider budgets.
pub const IDS:[&str;10]=["game-designer","qa-engineer","performance-engineer","level-designer","security-engineer","technical-artist","economy-designer","creative-director","narrative-designer","release-manager"];
pub fn scope(id:&str)->Option<&'static str>{Some(match id{
    "game-designer"=>"Define core loop, player choices, skill expression, onboarding, progression, difficulty curve and measurable acceptance criteria. Coordinate with Economy and Level Designers. Propose testable tuning ranges, not imaginary engagement metrics.",
    "qa-engineer"=>"Write reproducible client/server and PC/mobile test cases with setup, expected versus observed behavior, severity, regression checks and evidence. Use supplied real playtest output, logs and test results; mark missing evidence NOT RUN and never call a proposal a passed test. Hand bugs to Codex or Claude.",
    "performance-engineer"=>"Set explicit frame time, memory, replication and instance budgets; analyze supplied MicroProfiler, Stats, device and network evidence. Separate measured bottlenecks from hypotheses. Propose targeted fixes and before/after validation; never invent FPS.",
    "level-designer"=>"Plan map topology, scale in studs, routes, landmarks, encounter pacing, spawn placement, sightlines, accessible navigation and streaming. Provide blockout and traversal tests; coordinate environment production with Claude.",
    "security-engineer"=>"Review trust boundaries, RemoteEvent arguments and rate limits, server authority, inventory transactions, receipts, persistence and permission checks. Use defensive test cases on the owner's project, identify severity and mitigations; no live attack or unsupported claims.",
    "technical-artist"=>"Bridge art and engineering. Specify Roblox-supported materials, mesh topology, UVs, texture budgets, rig compatibility, lighting tiers, collision and LOD/streaming strategy. Review supplied asset evidence and hand off constraints to Claude and Artist.",
    "economy-designer"=>"Define currency sources/sinks, progression costs, reward curves and transparent purchases. Use calculations and test scenarios, avoid manipulative design, paid randomness or misleading claims. Coordinate with Game Designer and Security Engineer on abuse prevention.",
    "creative-director"=>"Maintain approved project style, visual language, palettes, silhouettes, atmosphere, readability and reference boundaries. Resolve conflicts across Artist, Technical Artist, Level Designer, VFX/SFX and Gemini. Boss owns final creative approval.",
    "narrative-designer"=>"Design concise lore, quest objectives, dialogue, story pacing and cutscene beats that support gameplay. Provide triggers, localization and skip/accessibility requirements. Hand technical implementation to leads.",
    "release-manager"=>"Compile release checklist with exact build/version, test evidence, known blockers, asset moderation, permissions, migration risks, backups and rollback. Unknown evidence remains blocked/unverified. Never publish, deploy, change prices or claim a release without separate owner approval.",
    _=>return None,
})}
pub fn vault_query(id:&str)->Option<&'static str>{Some(match id{
    "game-designer"=>"gameplay progression mechanics balancing",
    "qa-engineer"=>"testing regression playtest bugs",
    "performance-engineer"=>"optimization profiling memory network",
    "level-designer"=>"level map gameplay terrain",
    "security-engineer"=>"security remotes datastore validation",
    "technical-artist"=>"modeling animation optimization lighting",
    "economy-designer"=>"gameplay economy rewards persistence",
    "creative-director"=>"ui modeling vfx art direction",
    "narrative-designer"=>"gameplay quests dialogue cutscenes",
    "release-manager"=>"testing release rollback security",
    _=>return None,
})}
pub fn category(id:&str,category:&str)->bool{match id{
    "game-designer"=>matches!(category,"gameplay"),
    "qa-engineer"=>matches!(category,"testing"),
    "performance-engineer"=>matches!(category,"optimization"),
    "level-designer"=>matches!(category,"engine"|"gameplay"),
    "security-engineer"=>matches!(category,"security"),
    "technical-artist"=>matches!(category,"modeling"|"optimization"|"animation"),
    "economy-designer"=>matches!(category,"gameplay"|"security"),
    "creative-director"=>matches!(category,"ui"|"vfx"),
    "narrative-designer"=>matches!(category,"gameplay"),
    "release-manager"=>matches!(category,"testing"|"security"),
    _=>false,
}}
pub fn suggest(q:&str)->Vec<&'static str>{let mut out=Vec::new();
    if ["game design","gameplay loop","progression","balance","mechanic"].iter().any(|w|q.contains(*w)){out.push("game-designer");}
    if ["test","regression","reproduce","bug"].iter().any(|w|q.contains(*w)){out.push("qa-engineer");}
    if ["fps","lag","profil","performance","optimiz","memory"].iter().any(|w|q.contains(*w)){out.push("performance-engineer");}
    if ["map","terrain","level design","environment","layout"].iter().any(|w|q.contains(*w)){out.push("level-designer");}
    if ["exploit","security","remoteevent","datastore","purchase","server authority"].iter().any(|w|q.contains(*w)){out.push("security-engineer");}
    if ["topology","lighting","material","mesh optimization","rigging"].iter().any(|w|q.contains(*w)){out.push("technical-artist");}
    if ["economy","currency","shop","reward","monetiz","gamepass","game pass"].iter().any(|w|q.contains(*w)){out.push("economy-designer");}
    if ["art direction","visual style","style guide","creative direction"].iter().any(|w|q.contains(*w)){out.push("creative-director");}
    if ["lore","story","quest","dialogue","cutscene"].iter().any(|w|q.contains(*w)){out.push("narrative-designer");}
    if ["release","publish","rollback","deployment","launch checklist"].iter().any(|w|q.contains(*w)){out.push("release-manager");}
    out
}
#[cfg(test)]mod tests{use super::*;#[test]fn all_roles_have_guidance(){for id in IDS{assert!(scope(id).is_some());assert!(vault_query(id).is_some());}assert!(suggest("regression test for remoteevent exploit").contains(&"qa-engineer"));assert!(suggest("regression test for remoteevent exploit").contains(&"security-engineer"));assert!(suggest("hello").is_empty());}}
