//! Skills page (all skills, the session's skill tree, what each may call) and MCP page.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use super::{Theme, fit, panel};
use crate::app::{App, McpEntry};
use crate::derive::tokens;
use crate::overview::{session_tree, skill_rows};

fn heading(text: &str) -> Line<'static> {
    Line::from(Span::styled(text.to_string(), Theme::title()))
}

fn styled(text: impl Into<String>, color: ratatui::style::Color) -> Span<'static> {
    Span::styled(text.into(), Style::default().fg(color))
}

pub fn render_skills(f: &mut Frame, area: Rect, app: &mut App) {
    let c = Theme::c();
    let home = std::env::var("HOME").unwrap_or_default();
    let rows = skill_rows(&app.store.skills, app.api.directory(), &home);
    let hidden = rows.iter().filter(|r| r.hidden.is_some()).count();
    let width = area.width.saturating_sub(4) as usize;
    let mut lines: Vec<Line> = Vec::new();

    lines.push(heading("This session"));
    let tree = session_tree(&app.store, &app.root);
    if tree.is_empty() {
        lines.push(Line::from(Span::styled("  no session yet", Theme::muted())));
    }
    for row in &tree {
        let indent = if row.depth == 0 { "  ".to_string() } else { format!("{}└ ", "  ".repeat(row.depth)) };
        let mut spans = vec![Span::raw(indent), styled(row.label.clone(), c.text)];
        if row.tokens > 0.0 {
            spans.push(styled(format!("  {}", tokens(row.tokens)), c.dim));
        }
        spans.push(styled("  ⟶ ", c.dim));
        spans.push(if row.skills.is_empty() { styled("no skills", c.dim) } else { styled(row.skills.join(", "), c.aqua) });
        lines.push(Line::from(spans));
    }

    lines.push(Line::default());
    lines.push(heading(&format!("Skills · {} available", rows.len() - hidden)));
    let name_w = rows.iter().map(|r| r.name.chars().count()).max().unwrap_or(0).min(28);
    for r in rows.iter().filter(|r| r.hidden.is_none()) {
        let tag = format!("{} {:<9}", if r.fork { "⑂ fork  " } else { "  inline" }, r.source);
        let tier = r.tier.as_deref().map(|t| format!(" {t}")).unwrap_or_default();
        let flags = if r.flags.is_empty() { String::new() } else { format!(" [{}]", r.flags.join(", ")) };
        let used = name_w + tag.chars().count() + tier.chars().count() + flags.chars().count() + 6;
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled(format!("{:<name_w$}", fit(&r.name, name_w)), Theme::text().add_modifier(Modifier::BOLD)),
            styled(format!("  {tag}"), if r.fork { c.yellow } else { c.dim }),
            styled(tier, c.blue),
            styled(flags, c.muted),
            styled(format!("  {}", fit(&r.description, width.saturating_sub(used))), c.muted),
        ]));
        if !r.calls.is_empty() {
            lines.push(Line::from(vec![
                Span::raw(format!("  {:name_w$}  ", "")),
                styled("may call ⟶ ", c.dim),
                styled(r.calls.join(", "), c.aqua),
            ]));
        }
    }

    if hidden > 0 {
        lines.push(Line::default());
        lines.push(heading(&format!("Hidden · {hidden} (not usable in AIOven)")));
        for r in rows.iter().filter(|r| r.hidden.is_some()) {
            lines.push(Line::from(vec![
                Span::raw("  "),
                styled(format!("{:<name_w$}", fit(&r.name, name_w)), c.muted),
                styled(format!("  {:<9}", r.source), c.dim),
                styled(format!("  {}", r.hidden.clone().unwrap_or_default()), c.red),
            ]));
        }
    }

    // ↑↓ scroll; clamp so the last line stays reachable
    let max = lines.len().saturating_sub(area.height.saturating_sub(2) as usize);
    app.list_sel = app.list_sel.min(max);
    let title = "SKILLS · ⑂ fork runs in a child session · ↑↓ scroll · Ctrl+T s opens a used skill";
    f.render_widget(Paragraph::new(lines).block(panel(title)).scroll((app.list_sel as u16, 0)), area);
}

pub fn render_mcp(f: &mut Frame, area: Rect, app: &App) {
    let c = Theme::c();
    let title = "MCP SERVERS · ↑↓ select · Enter connect / disconnect (this run) or add preset";
    if app.mcp.is_none() {
        f.render_widget(Paragraph::new(Span::styled("loading MCP servers…", Theme::muted())).block(panel(title)), area);
        return;
    }
    let entries = app.mcp_entries();
    let width = area.width.saturating_sub(4) as usize;
    let mut lines: Vec<Line> = Vec::new();
    if !entries.iter().any(|e| matches!(e, McpEntry::Server(_))) {
        lines.push(Line::from(Span::styled("  no MCP servers configured", Theme::muted())));
    }
    for (i, entry) in entries.iter().enumerate() {
        let selected = i == app.list_sel;
        let cursor = Span::styled(if selected { "▸ " } else { "  " }, Style::default().fg(c.aqua));
        let line = match entry {
            McpEntry::Server(row) => {
                let (mark, color, state) = match row.status.as_str() {
                    "connected" => ("●", c.green, format!("connected · {} tools", row.tools.len())),
                    "disabled" => ("○", c.dim, "disconnected".to_string()),
                    "needs_auth" => ("◐", c.yellow, "needs login (opencode mcp auth)".to_string()),
                    "needs_client_registration" => ("◐", c.yellow, "needs a client id in config".to_string()),
                    _ => ("✗", c.red, format!("failed: {}", row.error.clone().unwrap_or_default())),
                };
                Line::from(vec![
                    cursor,
                    styled(format!("{mark} "), color),
                    Span::styled(row.name.clone(), Theme::text().add_modifier(Modifier::BOLD)),
                    styled(format!("  {}", fit(&state, width.saturating_sub(row.name.chars().count() + 6))), color),
                ])
            }
            McpEntry::Preset(name, description, command) => Line::from(vec![
                cursor,
                styled("+ ", c.aqua),
                styled(format!("add {name}"), c.aqua),
                styled(format!("  {description} · {}", command.join(" ")), c.muted),
            ]),
        };
        lines.push(if selected { line.style(Style::default().bg(c.selected)) } else { line });
    }

    // tools of the selected server
    if let Some(McpEntry::Server(row)) = entries.get(app.list_sel) {
        if !row.tools.is_empty() {
            lines.push(Line::default());
            lines.push(heading(&format!("{} tools (the model sees them as {}_<tool>)", row.name, row.name)));
            lines.push(Line::from(styled(format!("  {}", row.tools.join(" · ")), c.muted)));
        }
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        "  connect / disconnect lasts until restart; set \"enabled\": false under mcp.<name> in your config to keep one off",
        Theme::muted(),
    )));
    f.render_widget(Paragraph::new(lines).block(panel(title)).wrap(Wrap { trim: false }), area);
}
