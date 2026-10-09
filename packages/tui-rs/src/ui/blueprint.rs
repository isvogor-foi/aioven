//! Blueprint tab: recipe components with status and their changed files; skill tabs.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use super::{Theme, panel};
use crate::app::App;
use crate::plan_model::{self, Status};

/// T31: the design to show and where it came from: recipe file → chat design → changed files.
/// Files: the session diff, else the files the agents wrote (T32, e.g. outside a git repo).
fn source(app: &App) -> (plan_model::Design, &'static str, Vec<crate::types::FileDiff>) {
    let mut diffs = app.store.diffs.get(&app.root).cloned().unwrap_or_default();
    if diffs.is_empty() {
        let dir = app.store.sessions.get(&app.root).map(|s| s.directory.clone()).unwrap_or_default();
        diffs = crate::derive::touched_files(&app.store, &app.tabs(), &dir);
    }
    if let Some(d) = app.recipe.as_deref().map(plan_model::design).filter(|d| !d.is_empty()) {
        return (d, "from recipe", diffs);
    }
    if let Some(d) = crate::derive::chat_design(&app.store, &app.root) {
        return (d, "from chat design", diffs);
    }
    let components = plan_model::infer(&diffs);
    (plan_model::Design { components, ..Default::default() }, "from changed files", diffs)
}

/// (done, total) components of the design; (0, 0) when it only comes from changed files.
pub fn progress(app: &App) -> (usize, usize) {
    let (design, from, _) = source(app);
    if from == "from changed files" {
        return (0, 0);
    }
    let todos = app.store.todos.get(&app.root).cloned().unwrap_or_default();
    let done = design.components.iter().filter(|c| plan_model::status(c, &todos) == Status::Completed).count();
    (done, design.components.len())
}

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let todos = app.store.todos.get(&app.root).cloned().unwrap_or_default();
    let (design, source, diffs) = source(app);
    let planned = if source == "from changed files" { Vec::new() } else { design.components.clone() };
    let components = design.components.clone();
    let (by, other) = plan_model::assign(&components, &diffs);
    // P7: the selected file is highlighted while the blueprint has focus ([ ] select, ⏎ diff)
    let selected = (app.focus == crate::keys::Focus::Files).then(|| app.selected_file()).flatten();
    let file_style = |d: &crate::types::FileDiff| {
        if selected.is_some() && d.file == selected { Theme::text().bg(Theme::c().selected).add_modifier(Modifier::BOLD) } else { Theme::text() }
    };
    let interfaces = design.interfaces.clone();
    let links = design.links.clone();
    let mut lines = vec![Line::from(Span::styled(source, Theme::muted())), Line::default()];
    // T33: boxes with interfaces and ports when there is a design and room for it; else the list below
    let width = area.width.saturating_sub(2) as usize;
    let diagram = !planned.is_empty() && width >= super::diagram::MIN_WIDTH;
    if diagram {
        let boxes = super::diagram::boxes(
            &design,
            |i| plan_model::status(&components[i], &todos),
            |i| by[i].iter().filter_map(|d| d.file.clone()).collect(),
        );
        lines.extend(super::diagram::lines(&boxes, &links, width));
    }
    for (i, c) in components.iter().enumerate().filter(|_| !diagram) {
        if planned.is_empty() && by[i].is_empty() {
            continue;
        }
        let st = if planned.is_empty() { Status::InProgress } else { plan_model::status(c, &todos) };
        let (icon, color) = match st {
            Status::Completed => ("✓", Theme::c().green),
            Status::InProgress => ("⏳", Theme::c().aqua),
            Status::Pending => ("○", Theme::c().muted),
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{icon} "), Style::default().fg(color)),
            Span::styled(c.name.clone(), Theme::text().add_modifier(Modifier::BOLD)),
            Span::styled(if c.new { "  new" } else { "  reuse" }, Theme::muted()),
        ]));
        for (_, sig) in interfaces.iter().filter(|(n, _)| *n == c.name) {
            lines.push(Line::from(vec![
                Span::styled("    ◇ ", Style::default().fg(Theme::c().blue)),
                Span::styled(sig.clone(), Style::default().fg(Theme::c().code)),
            ]));
        }
        if by[i].is_empty() {
            lines.push(Line::from(Span::styled(format!("    {}", if c.paths.is_empty() { "no files yet".into() } else { c.paths.join(", ") }), Style::default().fg(Theme::c().dim))));
        }
        for d in &by[i] {
            let mut row = vec![Span::styled(format!("    {}", d.file.clone().unwrap_or_default()), file_style(d))];
            row.extend(counts(d));
            lines.push(Line::from(row));
        }
    }
    if !links.is_empty() && !diagram {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("COMMUNICATION", Theme::muted().add_modifier(Modifier::BOLD))));
        for (from, to, what) in &links {
            lines.push(Line::from(vec![
                Span::styled(format!("    {from} "), Theme::text()),
                Span::styled("→ ", Style::default().fg(Theme::c().aqua)),
                Span::styled(format!("{to}  "), Theme::text()),
                Span::styled(what.clone(), Theme::muted()),
            ]));
        }
    }
    if !other.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled("OTHER CHANGED FILES", Theme::muted().add_modifier(Modifier::BOLD))));
        for d in other {
            let mut row = vec![Span::styled(format!("    {}", d.file.clone().unwrap_or_default()), file_style(d))];
            row.extend(counts(d));
            lines.push(Line::from(row));
        }
    }
    if components.is_empty() && diffs.is_empty() {
        lines.push(Line::from(Span::styled("No recipe and no changed files yet.", Theme::muted())));
    }
    let (done, total) = progress(app);
    let mut title = if total > 0 { format!("BLUEPRINT {done}/{total}") } else { "BLUEPRINT".into() };
    if selected.is_some() {
        title.push_str(" · [ ] file · ⏎ diff");
    }
    let focused = app.focus == crate::keys::Focus::Files;
    let max_scroll = (lines.len() as u16).saturating_sub(area.height.saturating_sub(2));
    f.render_widget(
        Paragraph::new(lines)
            .block(super::panel_focus(&title, focused))
            .wrap(Wrap { trim: false })
            .scroll((app.files_scroll.min(max_scroll), 0)),
        area,
    );
}

pub fn render_skill(f: &mut Frame, area: Rect, app: &App, name: &str) {
    let skill = app.store.skills.iter().find(|s| s.name == name);
    let mut lines = vec![
        Line::from(Span::styled(name.to_string(), Theme::title())),
        Line::default(),
        Line::from(Span::styled(skill.and_then(|s| s.description.clone()).unwrap_or_else(|| "(no description)".into()), Theme::text())),
        Line::default(),
        Line::from(Span::styled("Used in this session by:", Theme::muted())),
    ];
    for (i, id) in app.tabs().iter().enumerate() {
        let used = app.store.messages(id).iter().any(|m| {
            app.store.parts(m.id()).iter().any(|p| matches!(&p.kind, crate::types::PartKind::Tool { tool, state, .. } if tool == "skill" && state.input().get("name").and_then(|v| v.as_str()) == Some(name)))
        });
        if used {
            lines.push(Line::from(Span::styled(format!("  {i} {}", crate::derive::agent_name(&app.store, id, i)), Theme::text())));
        }
    }
    lines.push(Line::default());
    lines.push(Line::from(Span::styled("esc back · alt+s next skill", Theme::muted())));
    f.render_widget(Paragraph::new(lines).block(panel("SKILL")).wrap(Wrap { trim: false }), area);
}

/// `+12 −3`, or `written` for files known only from the agents' write calls (T32: no git diff).
fn counts(d: &crate::types::FileDiff) -> Vec<Span<'static>> {
    if d.status.as_deref() == Some("touched") {
        return vec![Span::styled("  written", Theme::muted())];
    }
    vec![
        Span::styled(format!(" +{}", d.additions), Style::default().fg(Theme::c().green)),
        Span::styled(format!(" −{}", d.deletions), Style::default().fg(Theme::c().red)),
    ]
}
