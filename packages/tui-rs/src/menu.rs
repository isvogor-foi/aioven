//! T14 Menu: Ctrl+P settings/command popup items and filtering (pure).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Model { provider: String, model: String },
    Agent(String),
    Detail(bool),
    Blueprint,
    StopAll,
    Background,
    Connect,
    Usage,
    Skills,
    Mcp,
    Memory,
    Sessions,
    Rename,
    Delete,
    Undo,
    Rewind,
    Redo,
    Export,
    Variant(Option<String>),
    Theme(String),
    AgentModels,
    Cheatsheet,
    Terse(String),
    Mode(String),
    TierModel { tier: String, provider: String, model: String },
    Quit,
}

pub struct Context<'a> {
    pub agent: &'a str,
    pub compact: bool,
    /// (provider, model, label) of connected providers
    pub models: &'a [(String, String, String)],
    pub current_model: Option<&'a (String, String)>,
    /// current caveman level (aioven.terse; default ultra)
    pub terse: &'a str,
    /// permission mode
    pub mode: &'a str,
    /// current tier models "provider/model" by tier name
    pub tiers: &'a [(String, String)],
    /// a session exists (P8: none until the first prompt)
    pub has_session: bool,
    /// P5: the session has an undone turn
    pub reverted: bool,
    /// P6: variants of the current model and the chosen one
    pub variants: &'a [String],
    pub variant: Option<&'a str>,
    /// P15: active theme name
    pub theme: &'a str,
}

pub const MODES: [(&str, &str); 4] = [
    ("normal", "your config as is"),
    ("ask", "ask before edits, bash and web"),
    ("accept-edits", "edits that would ask go ahead"),
    ("read-only", "no edits, bash asks"),
];

pub fn items(ctx: &Context) -> Vec<(String, Item)> {
    let mut out = vec![
        (format!("Agent: bake{}", if ctx.agent == "bake" { "  ✓" } else { "" }), Item::Agent("bake".into())),
        (format!("Agent: recipe{}", if ctx.agent == "recipe" { "  ✓" } else { "" }), Item::Agent("recipe".into())),
        (
            if ctx.compact { "Transcript: show full detail".to_string() } else { "Transcript: compact".to_string() },
            Item::Detail(!ctx.compact),
        ),
        ("Open blueprint".into(), Item::Blueprint),
        ("Agents & models…".into(), Item::AgentModels),
        ("Keyboard shortcuts (F1)".into(), Item::Cheatsheet),
        ("Sessions…".into(), Item::Sessions),
        ("Connect provider…".into(), Item::Connect),
        ("Usage stats (heat map)".into(), Item::Usage),
        ("Skills: all skills & session tree (Ctrl+T k)".into(), Item::Skills),
        ("MCP servers: status, tools, add Playwright (Ctrl+T m)".into(), Item::Mcp),
        ("Memory: what the agents remember about this project (Ctrl+T n)".into(), Item::Memory),
        ("Move running tasks to background".into(), Item::Background),
        ("Stop all agents".into(), Item::StopAll),
        ("Quit".into(), Item::Quit),
    ];
    if ctx.has_session {
        out.push(("Session: rename…".into(), Item::Rename));
        out.push(("Session: undo last turn (reverts files)".into(), Item::Undo));
        out.push(("Session: rewind to a prompt… (Ctrl+T r)".into(), Item::Rewind));
        if ctx.reverted {
            out.push(("Session: redo (restore undone turn)".into(), Item::Redo));
        }
        out.push(("Session: export transcript (.md)".into(), Item::Export));
        out.push(("Session: delete…".into(), Item::Delete));
    }
    if !ctx.variants.is_empty() {
        out.push((format!("Reasoning: default{}", if ctx.variant.is_none() { "  ✓" } else { "" }), Item::Variant(None)));
        for v in ctx.variants {
            let mark = if ctx.variant == Some(v.as_str()) { "  ✓" } else { "" };
            out.push((format!("Reasoning: {v}{mark}"), Item::Variant(Some(v.clone()))));
        }
    }
    for name in crate::ui::THEMES {
        let mark = if ctx.theme == name { "  ✓" } else { "" };
        out.push((format!("Theme: {name}{mark}"), Item::Theme(name.into())));
    }
    for (mode, about) in MODES {
        let mark = if ctx.mode == mode { "  ✓" } else { "" };
        out.push((format!("Permission mode: {mode} — {about}{mark}"), Item::Mode(mode.into())));
    }
    for level in ["ultra", "full", "lite", "off"] {
        let mark = if ctx.terse == level { "  ✓" } else { "" };
        out.push((format!("Caveman: {level}{mark}"), Item::Terse(level.into())));
    }
    for (provider, model, label) in ctx.models {
        for tier in ["small", "medium", "large"] {
            let current = ctx.tiers.iter().any(|(t, m)| t == tier && *m == format!("{provider}/{model}"));
            out.push((
                format!("Tier {tier}: {label}{}", if current { "  ✓" } else { "" }),
                Item::TierModel { tier: tier.into(), provider: provider.clone(), model: model.clone() },
            ));
        }
    }
    for (provider, model, label) in ctx.models {
        let current = ctx.current_model.is_some_and(|(p, m)| p == provider && m == model);
        out.push((
            format!("Model: {label}{}", if current { "  ✓" } else { "" }),
            Item::Model { provider: provider.clone(), model: model.clone() },
        ));
    }
    out
}

/// Indexes of items whose label contains every word of the query (case-insensitive).
pub fn filter(items: &[(String, Item)], query: &str) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    items
        .iter()
        .enumerate()
        .filter(|(_, (label, _))| {
            let l = label.to_lowercase();
            words.iter().all(|w| l.contains(w))
        })
        .map(|(i, _)| i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_mark_current_and_filter() {
        let models = vec![("gh".to_string(), "gpt-5-mini".to_string(), "GPT-5 mini · Copilot".to_string())];
        let current = ("gh".to_string(), "gpt-5-mini".to_string());
        let tiers = vec![("small".to_string(), "gh/gpt-5-mini".to_string())];
        let variants = vec!["high".to_string()];
        let ctx = Context {
            agent: "recipe",
            compact: true,
            models: &models,
            current_model: Some(&current),
            terse: "ultra",
            mode: "normal",
            tiers: &tiers,
            has_session: true,
            reverted: false,
            variants: &variants,
            variant: Some("high"),
            theme: "blue",
        };
        let list = items(&ctx);
        assert!(list.iter().any(|(l, _)| l == "Agent: recipe  ✓"));
        assert!(list.iter().any(|(l, _)| l == "Model: GPT-5 mini · Copilot  ✓"));
        let hits = filter(&list, "model mini");
        assert_eq!(hits.len(), 1);
        assert_eq!(list[hits[0]].1, Item::Model { provider: "gh".into(), model: "gpt-5-mini".into() });
        assert_eq!(filter(&list, "").len(), list.len());
        assert!(list.iter().any(|(l, i)| l == "Caveman: ultra  ✓" && *i == Item::Terse("ultra".into())));
        assert!(list.iter().any(|(l, _)| l == "Tier small: GPT-5 mini · Copilot  ✓"));
        assert_eq!(filter(&list, "tier large").len(), 1);
        assert!(list.iter().any(|(l, i)| l == "Reasoning: high  ✓" && *i == Item::Variant(Some("high".into()))));
        assert!(list.iter().any(|(l, _)| l == "Theme: blue  ✓"));
        assert!(list.iter().any(|(_, i)| *i == Item::Undo) && !list.iter().any(|(_, i)| *i == Item::Redo));
    }
}
