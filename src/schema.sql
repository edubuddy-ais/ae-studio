PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS workflows(id INTEGER PRIMARY KEY,title TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS workflow_steps(task_id INTEGER PRIMARY KEY REFERENCES tasks(id),workflow_id INTEGER NOT NULL REFERENCES workflows(id));
CREATE TABLE IF NOT EXISTS dependencies(task_id INTEGER NOT NULL REFERENCES tasks(id),requires_id INTEGER NOT NULL REFERENCES tasks(id),PRIMARY KEY(task_id,requires_id),CHECK(task_id>requires_id));
CREATE TABLE IF NOT EXISTS task_resources(task_id INTEGER NOT NULL REFERENCES tasks(id),resource TEXT NOT NULL,PRIMARY KEY(task_id,resource));
CREATE TABLE IF NOT EXISTS memory_events(id INTEGER PRIMARY KEY,task_id INTEGER REFERENCES tasks(id),kind TEXT NOT NULL,detail TEXT NOT NULL,created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE INDEX IF NOT EXISTS vault_receipt_digest ON memory_events(json_extract(detail,'$.receipt')) WHERE kind='vault_regression_receipt';
CREATE TABLE IF NOT EXISTS proposals(id INTEGER PRIMARY KEY,task_id INTEGER NOT NULL REFERENCES tasks(id),path TEXT NOT NULL,base_hash TEXT NOT NULL,content TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'pending',old_content TEXT,applied_hash TEXT);

CREATE TABLE IF NOT EXISTS audiovisual_plans(workflow_id INTEGER PRIMARY KEY REFERENCES workflows(id),vfx_draft INTEGER NOT NULL REFERENCES tasks(id),sfx_reply INTEGER NOT NULL REFERENCES tasks(id),vfx_revision INTEGER NOT NULL REFERENCES tasks(id),sfx_final INTEGER NOT NULL REFERENCES tasks(id));

CREATE TABLE IF NOT EXISTS studio_missions(workflow_id INTEGER PRIMARY KEY REFERENCES workflows(id),brief TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'planning',task_limit INTEGER NOT NULL,approved_plan_hash TEXT,final_hash TEXT);
CREATE TABLE IF NOT EXISTS studio_mission_tasks(task_id INTEGER PRIMARY KEY REFERENCES tasks(id),workflow_id INTEGER NOT NULL REFERENCES studio_missions(workflow_id),phase TEXT NOT NULL CHECK(phase IN ('planning','delivery')));
CREATE TABLE IF NOT EXISTS studio_mission_metadata(workflow_id INTEGER PRIMARY KEY REFERENCES studio_missions(workflow_id), title TEXT NOT NULL, due_utc TEXT, start_utc TEXT, fingerprint TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS studio_mission_fingerprints ON studio_mission_metadata(fingerprint);
CREATE TABLE IF NOT EXISTS studio_mission_concepts(task_id INTEGER PRIMARY KEY REFERENCES studio_mission_tasks(task_id), label TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS studio_regression_writes(
    task_id INTEGER PRIMARY KEY REFERENCES studio_mission_tasks(task_id),
    proposal_id INTEGER NOT NULL REFERENCES proposals(id),
    device TEXT NOT NULL CHECK(device IN ('pc','mobile')),
    triage_task_id INTEGER UNIQUE REFERENCES tasks(id),
    UNIQUE(proposal_id,device)
);
CREATE TABLE IF NOT EXISTS company_threads(id INTEGER PRIMARY KEY, title TEXT NOT NULL, active_revision INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS company_revisions(thread_id INTEGER NOT NULL REFERENCES company_threads(id), revision INTEGER NOT NULL,
    workflow_id INTEGER NOT NULL UNIQUE REFERENCES studio_missions(workflow_id), instruction TEXT NOT NULL, mode TEXT NOT NULL,
    context TEXT NOT NULL, paused INTEGER NOT NULL DEFAULT 0, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(thread_id,revision));
CREATE TABLE IF NOT EXISTS company_assistance(task_id INTEGER PRIMARY KEY REFERENCES tasks(id),
    workflow_id INTEGER NOT NULL REFERENCES studio_missions(workflow_id), requester INTEGER NOT NULL UNIQUE REFERENCES tasks(id),
    expertise TEXT NOT NULL, reason TEXT NOT NULL, context TEXT NOT NULL, deliverable TEXT NOT NULL,
    UNIQUE(workflow_id,expertise));
CREATE TABLE IF NOT EXISTS company_reviews(workflow_id INTEGER NOT NULL REFERENCES company_revisions(workflow_id),
    phase TEXT NOT NULL, decision TEXT NOT NULL, snapshot TEXT NOT NULL, feedback TEXT NOT NULL,
    created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY(workflow_id,phase));

CREATE TABLE IF NOT EXISTS research_cache(query_hash TEXT PRIMARY KEY, evidence TEXT NOT NULL, fetched INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS research_usage(day TEXT PRIMARY KEY, requests INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS research_requests(task_id INTEGER PRIMARY KEY REFERENCES tasks(id), requester_task_id INTEGER REFERENCES tasks(id), followup_task_id INTEGER REFERENCES tasks(id));

CREATE TABLE IF NOT EXISTS roblox_uploads(id INTEGER PRIMARY KEY, task_id INTEGER REFERENCES tasks(id), agent TEXT NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL, kind TEXT NOT NULL, mime TEXT NOT NULL, source TEXT NOT NULL, bytes BLOB NOT NULL, digest TEXT NOT NULL, creator TEXT NOT NULL, universe TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'pending', operation TEXT, asset_id TEXT, moderation TEXT, grant_state TEXT NOT NULL DEFAULT 'not_granted', created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);

CREATE TABLE IF NOT EXISTS roblox_pass_icon_updates(upload_id INTEGER PRIMARY KEY REFERENCES roblox_uploads(id),pass_id TEXT NOT NULL,universe TEXT NOT NULL,state TEXT NOT NULL,created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS roblox_asset_integrations(upload_id INTEGER PRIMARY KEY REFERENCES roblox_uploads(id),task_id INTEGER NOT NULL REFERENCES tasks(id));
CREATE TABLE IF NOT EXISTS provider_connections(provider TEXT PRIMARY KEY, model TEXT NOT NULL, secret BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS agent_profiles(id TEXT PRIMARY KEY, name TEXT NOT NULL, lead TEXT NOT NULL, instructions TEXT NOT NULL, skills TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS project_checkpoints(id INTEGER PRIMARY KEY, label TEXT NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE IF NOT EXISTS checkpoint_files(checkpoint_id INTEGER NOT NULL REFERENCES project_checkpoints(id), name TEXT NOT NULL, content TEXT NOT NULL, PRIMARY KEY(checkpoint_id,name));

CREATE TABLE IF NOT EXISTS company_quality_revision (
    workflow_id INTEGER NOT NULL REFERENCES studio_missions(workflow_id),
    review INTEGER NOT NULL REFERENCES tasks(id),
    correction INTEGER NOT NULL REFERENCES tasks(id),
    recheck INTEGER NOT NULL REFERENCES tasks(id),
    PRIMARY KEY(workflow_id, review)
);

-- Late QA rechecks gate release reviews without rewriting the original plan.
CREATE VIEW IF NOT EXISTS effective_dependencies AS
SELECT task_id, requires_id FROM dependencies
UNION ALL
SELECT mt.task_id, qr.recheck
FROM company_quality_revision qr
JOIN studio_mission_tasks mt USING(workflow_id)
JOIN tasks t ON t.id=mt.task_id
WHERE mt.phase='delivery' AND t.agent='release-manager';

CREATE TABLE IF NOT EXISTS generated_assets(
    id INTEGER PRIMARY KEY, project TEXT NOT NULL, source TEXT NOT NULL UNIQUE, owner TEXT NOT NULL,
    origin INTEGER NOT NULL, digest TEXT NOT NULL, bytes INTEGER NOT NULL, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS generated_assets_project ON generated_assets(project,id);
