//! Modal dialogs: stop confirmation, permission (y/a/n), question (↑↓ ⏎ esc).

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};

use super::{Theme, centered, panel};
use crate::app::{App, Dialog};
use crate::derive;

fn show(f: &mut Frame, area: Rect, title: &str, lines: Vec<Line>, accent: ratatui::style::Color) {
    show_wide(f, area, 64, title, lines, accent)
}

/// A dialog tall enough for its lines after wrapping, so the last ones (the key hints) are never cut off.
fn show_wide(f: &mut Frame, area: Rect, width: u16, title: &str, lines: Vec<Line>, accent: ratatui::style::Color) {
    let inner = width.min(area.width.saturating_sub(2)).saturating_sub(2).max(1) as usize;
    let h = lines.iter().map(|l| wrapped_rows(&l.to_string(), inner)).sum::<usize>() as u16 + 2;
    let rect = centered(area, width, h);
    f.render_widget(Clear, rect);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(title).border_style(Style::default().fg(accent)).style(Style::default().bg(Theme::c().panel))),
        rect,
    );
}

/// Rows a line takes when word-wrapped to `width` (a word longer than the width is split).
fn wrapped_rows(text: &str, width: usize) -> usize {
    let (mut rows, mut col) = (1, 0);
    for word in text.split(' ') {
        let len = word.chars().count();
        let need = if col == 0 { len } else { col + 1 + len };
        if need <= width {
            col = need;
            continue;
        }
        rows += usize::from(col > 0) + len.saturating_sub(1) / width;
        col = if len == 0 { 0 } else { (len - 1) % width + 1 };
    }
    rows
}

fn keys(k: &[(&str, &str)]) -> Line<'static> {
    let mut spans = Vec::new();
    for (key, what) in k {
        spans.push(Span::styled(format!(" {key} "), Style::default().fg(Theme::c().text).bg(Theme::c().selected).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(format!(" {what}   "), Theme::muted()));
    }
    Line::from(spans)
}

/// diff lines shown in the permission dialog before "… N more"
const DIFF_PREVIEW: usize = 16;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    if let Some(d) = &app.dialog {
        let text = match d {
            Dialog::StopOne(id) => {
                let name = derive::agent_name(&app.store, id, if *id == app.root { 0 } else { 1 });
                format!("Stop {name}?")
            }
            Dialog::StopAll(ids) => format!("Stop {} busy agent(s)?", ids.len()),
            Dialog::Delete(id) => {
                let title = app.store.sessions.get(id).map(|s| s.title.clone()).unwrap_or_default();
                show(f, area, "DELETE", vec![Line::from(Span::styled(format!("Delete session “{title}”?"), Theme::text())), Line::default(), keys(&[("y", "delete"), ("n", "keep")])], Theme::c().red);
                return;
            }
        };
        show(f, area, "STOP", vec![Line::from(Span::styled(text, Theme::text())), Line::default(), keys(&[("y", "stop"), ("n", "keep baking")])], Theme::c().red);
        return;
    }
    if let Some(p) = app.pending_permission() {
        let who = derive::agent_name(&app.store, &p.session_id, if p.session_id == app.root { 0 } else { 1 });
        let mut lines = vec![Line::from(vec![
            Span::styled(format!("{who} "), Theme::title()),
            Span::styled(format!("wants permission: {}", p.permission), Theme::text()),
        ])];
        for pat in p.patterns.iter().take(4) {
            lines.push(Line::from(Span::styled(format!("  {pat}"), Style::default().fg(Theme::c().code))));
        }
        // edits: preview the change itself
        if let Some(diff) = p.metadata.as_ref().and_then(|m| m.get("diff")).and_then(|d| d.as_str()) {
            let body: Vec<&str> = diff.lines().filter(|l| !l.starts_with("Index:") && !l.starts_with("===") && !l.starts_with("---") && !l.starts_with("+++")).collect();
            lines.push(Line::default());
            for l in body.iter().take(DIFF_PREVIEW) {
                let color = if l.starts_with('+') { Theme::c().green } else if l.starts_with('-') { Theme::c().red } else if l.starts_with("@@") { Theme::c().dim } else { Theme::c().muted };
                lines.push(Line::from(Span::styled(l.to_string(), Style::default().fg(color))));
            }
            if body.len() > DIFF_PREVIEW {
                lines.push(Line::from(Span::styled(format!("  … {} more lines", body.len() - DIFF_PREVIEW), Theme::muted())));
            }
        }
        lines.push(Line::default());
        lines.push(keys(&[("y", "once"), ("a", "always"), ("n", "reject")]));
        show(f, area, "PERMISSION", lines, Theme::c().yellow);
        return;
    }
    if let Some(q) = app.pending_question() {
        let draft = app.question_progress();
        let Some(info) = q.questions.get(draft.step) else { return };
        let c = Theme::c();
        let multiple = info.multiple == Some(true);
        let mut lines = Vec::new();
        if q.questions.len() > 1 {
            lines.push(Line::from(Span::styled(format!("question {} of {}", draft.step + 1, q.questions.len()), Theme::muted())));
        }
        lines.push(Line::from(Span::styled(info.question.clone(), Theme::text())));
        lines.push(Line::default());
        for (i, o) in info.options.iter().enumerate() {
            let sel = i == app.question_sel;
            let style = if sel { Style::default().fg(c.text).bg(c.selected).add_modifier(Modifier::BOLD) } else { Theme::text() };
            let mark = match (multiple, draft.picked.contains(&i)) {
                (true, true) => "[x] ",
                (true, false) => "[ ] ",
                _ => "",
            };
            lines.push(Line::from(vec![
                Span::styled(if sel { " ▸ " } else { "   " }, style),
                Span::styled(format!("{mark}{}", o.label), style),
                Span::styled(if o.description.is_empty() { String::new() } else { format!("  {}", o.description) }, Theme::muted()),
            ]));
        }
        if let Some(row) = info.custom_row() {
            let sel = row == app.question_sel;
            let style = if sel { Style::default().fg(c.text).bg(c.selected).add_modifier(Modifier::BOLD) } else { Theme::muted() };
            let mut spans = vec![Span::styled(if sel { " ▸ " } else { "   " }, style)];
            if draft.text.is_empty() && !sel {
                spans.push(Span::styled("type your own answer…", style));
            }
            if !draft.text.is_empty() || sel {
                spans.push(Span::styled(draft.text.clone(), Theme::text()));
            }
            if sel {
                spans.push(Span::styled("▏", Style::default().fg(c.aqua)));
            }
            lines.push(Line::from(spans));
        }
        lines.push(Line::default());
        let mut hints = vec![("↑↓", "choose")];
        if multiple {
            hints.push(("space", "tick"));
        }
        if info.custom_row().is_some() {
            hints.push(("type", "own answer"));
        }
        hints.push(("⏎", if draft.step + 1 < q.questions.len() { "next" } else { "answer" }));
        hints.push(("esc", "dismiss"));
        lines.push(keys(&hints));
        show_wide(f, area, 90, if info.header.is_empty() { "QUESTION" } else { &info.header }, lines, c.aqua);
    }
}
