//! Skills and MCP overview pages: rows shaped from server data (pure).

use std::collections::HashMap;

use crate::derive;
use crate::store::Store;
use crate::types::{McpState, PartKind, Skill};

pub struct SkillRow {
    pub name: String,
    pub description: String,
    /// "fork" runs in a child session; otherwise inline
    pub fork: bool,
    pub source: &'static str,
    pub tier: Option<String>,
    /// skills a forked skill may invoke (its `skills:` list)
    pub calls: Vec<String>,
    /// slash-only / model-only
    pub flags: Vec<&'static str>,
    /// why it is hidden (other host, missing tools)
    pub hidden: Option<String>,
}

/// Every skill, available ones first, each group by name.
pub fn skill_rows(skills: &[Skill], project_dir: &str, home: &str) -> Vec<SkillRow> {
    let mut rows: Vec<SkillRow> = skills
        .iter()
        .map(|s| SkillRow {
            name: s.name.clone(),
            description: s.description.clone().unwrap_or_default(),
            fork: s.context.as_deref() == Some("fork"),
            source: source(&s.location, project_dir, home),
            tier: s.tier.clone(),
            calls: s.skills.clone(),
            flags: [
                (s.model_invocable == Some(false)).then_some("slash only"),
                (s.slash == Some(false)).then_some("model only"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            hidden: s.incompatible.clone(),
        })
        .collect();
    rows.sort_by(|a, b| (a.hidden.is_some(), &a.name).cmp(&(b.hidden.is_some(), &b.name)));
    rows
}

/// Where a skill file comes from, by its path.
pub fn source(location: &str, project_dir: &str, home: &str) -> &'static str {
    if location.contains("/.claude/skills/synced/") {
        return "claude.ai";
    }
    if location == "<built-in>" || location.contains("/aioven/skills/") {
        return "bundled";
    }
    if !project_dir.is_empty() && location.starts_with(&format!("{}/", project_dir.trim_end_matches('/'))) {
        return "project";
    }
    if !home.is_empty() && location.starts_with(&format!("{}/", home.trim_end_matches('/'))) {
        return "personal";
    }
    "config"
}

pub struct TreeRow {
    pub depth: usize,
    pub label: String,
    /// skills this session invoked, in first-use order; `/name` = run by the user as a slash command
    pub skills: Vec<String>,
    pub tokens: f64,
}

/// The root session and its descendants (depth-first, oldest first) with the skills each one used.
pub fn session_tree(store: &Store, root: &str) -> Vec<TreeRow> {
    let mut out = Vec::new();
    if !root.is_empty() {
        walk(store, root, 0, &mut out);
    }
    out
}

fn walk(store: &Store, session: &str, depth: usize, out: &mut Vec<TreeRow>) {
    let title = store.sessions.get(session).map(|s| s.title.clone()).unwrap_or_default();
    let agent = derive::agent_name(store, session, depth);
    out.push(TreeRow {
        depth,
        label: if title.is_empty() || depth == 0 { agent } else { format!("{agent} · {title}") },
        skills: used_skills(store, session),
        tokens: derive::usage(store, session).total(),
    });
    let mut kids: Vec<_> = store.sessions.values().filter(|s| s.parent_id.as_deref() == Some(session)).collect();
    kids.sort_by(|a, b| (a.time.created, &a.id).cmp(&(b.time.created, &b.id)));
    for kid in kids {
        walk(store, &kid.id, depth + 1, out);
    }
}

fn used_skills(store: &Store, session: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !out.contains(&name) {
            out.push(name);
        }
    };
    for m in store.messages(session) {
        for p in store.parts(m.id()) {
            match &p.kind {
                PartKind::Text { metadata: Some(meta), .. } => {
                    if let Some(name) = meta.get("skill").and_then(|v| v.as_str()) {
                        add(format!("/{name}"));
                    }
                }
                PartKind::Tool { tool, state, .. } if tool == "skill" => {
                    if let Some(name) = state.input().get("name").and_then(|v| v.as_str()) {
                        add(name.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    // live `command.executed` events cover prompts whose messages are not loaded yet
    for name in store.commands_run.get(session).into_iter().flatten() {
        if store.skills.iter().any(|s| &s.name == name) {
            add(format!("/{name}"));
        }
    }
    out
}

pub struct McpRow {
    pub name: String,
    pub status: String,
    pub error: Option<String>,
    pub tools: Vec<String>,
}

impl McpRow {
    pub fn connected(&self) -> bool {
        self.status == "connected"
    }
}

/// Configured servers by name, with the tools each connected one offers.
pub fn mcp_rows(status: &HashMap<String, McpState>, tools: &HashMap<String, Vec<String>>) -> Vec<McpRow> {
    let mut rows: Vec<McpRow> = status
        .iter()
        .map(|(name, s)| McpRow {
            name: name.clone(),
            status: s.status.clone(),
            error: s.error.clone(),
            tools: tools.get(name).cloned().unwrap_or_default(),
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

/// One-key MCP presets the page offers when they are not configured yet.
/// One-key MCP servers that need no API key.
pub const PRESETS: &[(&str, &str, &[&str])] = &[
    ("playwright", "browser automation (Playwright)", &["npx", "-y", "@playwright/mcp@latest"]),
    ("context7", "up-to-date library docs (Context7)", &["npx", "-y", "@upstash/context7-mcp@latest"]),
    ("chrome-devtools", "debug pages in Chrome: console, network, performance", &["npx", "-y", "chrome-devtools-mcp@latest"]),
];

/// Presets whose name is not configured.
pub fn missing_presets(rows: &[McpRow]) -> Vec<&'static (&'static str, &'static str, &'static [&'static str])> {
    PRESETS.iter().filter(|(name, _, _)| !rows.iter().any(|r| r.name == *name)).collect()
}

/// The memory page: folder, MEMORY.md, and every other note (name, body).
#[derive(Debug, Clone, Default)]
pub struct Memory {
    pub dir: String,
    pub index: String,
    pub notes: Vec<(String, String)>,
}

/// Same folder as the server's `AIOvenMemory.dir`: `$XDG_DATA_HOME/opencode/memory/<projectID>`.
pub fn memory_dir(project_id: &str) -> String {
    let data = std::env::var("XDG_DATA_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.local/share", std::env::var("HOME").unwrap_or_default()));
    format!("{data}/opencode/memory/{project_id}")
}

pub fn read_memory(dir: &str) -> Memory {
    let index = std::fs::read_to_string(format!("{dir}/MEMORY.md")).unwrap_or_default();
    let mut notes: Vec<(String, String)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|name| name.ends_with(".md") && name != "MEMORY.md")
                .map(|name| {
                    let body = std::fs::read_to_string(format!("{dir}/{name}")).unwrap_or_default();
                    (name, body)
                })
                .collect()
        })
        .unwrap_or_default();
    notes.sort();
    Memory { dir: dir.to_string(), index, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, location: &str) -> Skill {
        Skill { name: name.into(), location: location.into(), ..Default::default() }
    }

    #[test]
    fn memory_reads_index_and_notes() {
        let dir = std::env::temp_dir().join(format!("aioven-mem-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("MEMORY.md"), "- [Tabs](tabs.md) — prefers tabs").unwrap();
        std::fs::write(dir.join("tabs.md"), "The user prefers tabs.").unwrap();
        let m = read_memory(dir.to_str().unwrap());
        assert!(m.index.contains("prefers tabs"));
        assert_eq!(m.notes, vec![("tabs.md".to_string(), "The user prefers tabs.".to_string())]);
        assert_eq!(read_memory("/nonexistent/x").notes.len(), 0);
    }

    #[test]
    fn bundled_skills_are_labelled() {
        assert_eq!(source("<built-in>", "/p", "/h"), "bundled");
    }

    #[test]
    fn skill_rows_sort_hidden_last_and_label_sources() {
        let mut hidden = skill("browser", "/home/me/.claude/skills/synced/browser/SKILL.md");
        hidden.incompatible = Some("needs claude in chrome".into());
        let mut review = skill("review", "/work/app/.claude/skills/review/SKILL.md");
        review.context = Some("fork".into());
        review.skills = vec!["lint".into()];
        review.model_invocable = Some(false);
        let rows = skill_rows(&[hidden, review, skill("caveman", "/home/me/.agents/skills/caveman/SKILL.md")], "/work/app", "/home/me");
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["caveman", "review", "browser"]);
        assert_eq!(rows[0].source, "personal");
        assert_eq!((rows[1].source, rows[1].fork, rows[1].calls.clone(), rows[1].flags.clone()), ("project", true, vec!["lint".to_string()], vec!["slash only"]));
        assert_eq!((rows[2].source, rows[2].hidden.as_deref()), ("claude.ai", Some("needs claude in chrome")));
    }

    #[test]
    fn session_tree_shows_slash_skills_but_not_plain_commands() {
        let mut store = Store::default();
        store.skills = vec![skill("review", "/x/review/SKILL.md")];
        store.sessions.insert("root".into(), crate::types::Session { id: "root".into(), ..Default::default() });
        store.sessions.insert(
            "kid".into(),
            crate::types::Session { id: "kid".into(), parent_id: Some("root".into()), title: "Find files".into(), ..Default::default() },
        );
        let wire = r#"{"type":"command.executed","properties":{"name":"review","sessionID":"root","arguments":"src","messageID":"msg_1"}}"#;
        assert_eq!(
            crate::types::Event::parse(wire),
            Some(crate::types::Event::CommandExecuted { session_id: "root".into(), name: "review".into() })
        );
        for name in ["review", "init", "review"] {
            crate::store::apply(&mut store, crate::types::Event::CommandExecuted { session_id: "root".into(), name: name.into() });
        }
        // the durable marker on a stored prompt (survives reloads)
        let ev = |json: &str| crate::types::Event::parse(json).expect("event parses");
        crate::store::apply(&mut store, ev(r#"{"type":"message.updated","properties":{"sessionID":"root","info":{"id":"m1","sessionID":"root","role":"user","time":{"created":1},"agent":"bake"}}}"#));
        crate::store::apply(&mut store, ev(r#"{"type":"message.part.updated","properties":{"sessionID":"root","part":{"id":"p1","messageID":"m1","sessionID":"root","type":"text","text":"Review…","metadata":{"skill":"lint"}}}}"#));
        let tree = session_tree(&store, "root");
        assert_eq!(tree.len(), 2);
        assert_eq!((tree[0].depth, tree[0].skills.clone()), (0, vec!["/lint".to_string(), "/review".to_string()]));
        assert_eq!((tree[1].depth, tree[1].label.as_str()), (1, "agent · Find files"));
    }

    #[test]
    fn mcp_rows_and_presets() {
        let status = HashMap::from([
            ("github".to_string(), McpState { status: "connected".into(), error: None }),
            ("db".to_string(), McpState { status: "failed".into(), error: Some("spawn ENOENT".into()) }),
        ]);
        let tools = HashMap::from([("github".to_string(), vec!["search".to_string(), "issue".to_string()])]);
        let rows = mcp_rows(&status, &tools);
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["db", "github"]);
        assert_eq!(rows[1].tools.len(), 2);
        assert!(rows[1].connected() && !rows[0].connected());
        assert_eq!(missing_presets(&rows)[0].0, "playwright");
    }
}
