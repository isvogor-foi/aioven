//! T33 Diagram: the design as a grid of boxes with interfaces and ports; labelled arrows between neighbours.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::{Theme, fit};
use crate::plan_model::{Design, Status};

pub struct BoxModel {
    pub name: String,
    pub status: Status,
    pub new: bool,
    pub interfaces: Vec<String>,
    /// (what, to)
    pub outs: Vec<(String, String)>,
    /// (what, from)
    pub ins: Vec<(String, String)>,
    pub files: Vec<String>,
}

pub const MIN_WIDTH: usize = 64;
const GAP: usize = 9;

/// One box per component; ports come from the links (out: from this box, in: to it).
pub fn boxes(design: &Design, status: impl Fn(usize) -> Status, files: impl Fn(usize) -> Vec<String>) -> Vec<BoxModel> {
    design
        .components
        .iter()
        .enumerate()
        .map(|(i, c)| BoxModel {
            name: c.name.clone(),
            status: status(i),
            new: c.new,
            interfaces: design.interfaces.iter().filter(|(n, _)| *n == c.name).map(|(_, s)| s.clone()).collect(),
            outs: design.links.iter().filter(|(f, _, _)| *f == c.name).map(|(_, t, w)| (w.clone(), t.clone())).collect(),
            ins: design.links.iter().filter(|(_, t, _)| *t == c.name).map(|(f, _, w)| (w.clone(), f.clone())).collect(),
            files: files(i),
        })
        .collect()
}

/// Lines of the grid for `width` columns.
pub fn lines(boxes: &[BoxModel], links: &[(String, String, String)], width: usize) -> Vec<Line<'static>> {
    let cols = ((width + GAP) / (26 + GAP)).clamp(1, boxes.len().max(1));
    let bw = ((width - GAP * (cols - 1)) / cols).min(40);
    let mut out = Vec::new();
    for row in boxes.chunks(cols) {
        let cells: Vec<Vec<Line<'static>>> = row.iter().map(|b| cell(b, bw)).collect();
        let height = cells.iter().map(Vec::len).max().unwrap_or(0);
        for y in 0..height {
            let mut spans: Vec<Span<'static>> = Vec::new();
            for (x, c) in cells.iter().enumerate() {
                match c.get(y) {
                    Some(l) => spans.extend(l.spans.iter().cloned()),
                    None => spans.push(Span::raw(" ".repeat(bw))),
                }
                if x + 1 < cells.len() {
                    spans.push(gap(&row[x].name, &row[x + 1].name, links, y));
                }
            }
            out.push(Line::from(spans));
        }
        out.push(Line::default());
    }
    out
}

/// The gap between two neighbours: the link label on line 1, the arrow on line 2.
fn gap(left: &str, right: &str, links: &[(String, String, String)], y: usize) -> Span<'static> {
    let fwd = links.iter().find(|(f, t, _)| f == left && t == right);
    let back = links.iter().find(|(f, t, _)| f == right && t == left);
    let style = Style::default().fg(Theme::c().aqua);
    match (y, fwd, back) {
        (1, Some(l), _) | (1, None, Some(l)) => Span::styled(format!(" {:^w$} ", fit(&l.2, GAP - 2), w = GAP - 2), Theme::muted()),
        (2, Some(_), Some(_)) => Span::styled(format!("◀{}▶", "─".repeat(GAP - 2)), style),
        (2, Some(_), None) => Span::styled(format!("{}▶", "─".repeat(GAP - 1)), style),
        (2, None, Some(_)) => Span::styled(format!("◀{}", "─".repeat(GAP - 1)), style),
        _ => Span::raw(" ".repeat(GAP)),
    }
}

/// A box of exactly `bw` columns: title border, status, interfaces (◇), ports (▶ out, ◀ in), files.
fn cell(b: &BoxModel, bw: usize) -> Vec<Line<'static>> {
    let inner = bw.saturating_sub(4);
    let border = Style::default().fg(match b.status {
        Status::Completed => Theme::c().green,
        Status::InProgress => Theme::c().aqua,
        Status::Pending => Theme::c().dim,
    });
    let title = fit(&b.name, bw.saturating_sub(5));
    let top = vec![
        Span::styled("┏ ", border),
        Span::styled(title.clone(), Theme::text().add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {}┓", "━".repeat(bw.saturating_sub(4 + title.chars().count()))), border),
    ];
    let row = |mark: &str, mark_style: Style, text: String, style: Style| {
        let text = fit(&text, inner.saturating_sub(mark.chars().count()));
        let pad = inner.saturating_sub(mark.chars().count() + text.chars().count());
        Line::from(vec![
            Span::styled("┃ ", border),
            Span::styled(mark.to_string(), mark_style),
            Span::styled(text, style),
            Span::raw(" ".repeat(pad)),
            Span::styled(" ┃", border),
        ])
    };
    let (icon, color) = match b.status {
        Status::Completed => ("✓ ", Theme::c().green),
        Status::InProgress => ("⏳ ", Theme::c().aqua),
        Status::Pending => ("○ ", Theme::c().muted),
    };
    let mut lines = vec![Line::from(top), row(icon, Style::default().fg(color), (if b.new { "new" } else { "reuse" }).into(), Theme::muted())];
    let code = Style::default().fg(Theme::c().code);
    lines.extend(b.interfaces.iter().map(|s| row("◇ ", Style::default().fg(Theme::c().blue), s.clone(), code)));
    lines.extend(b.outs.iter().map(|(w, to)| row("▶ ", Style::default().fg(Theme::c().aqua), port(w, "→", to), Theme::text())));
    lines.extend(b.ins.iter().map(|(w, from)| row("◀ ", Style::default().fg(Theme::c().yellow), port(w, "←", from), Theme::text())));
    lines.extend(b.files.iter().map(|f| row("· ", Theme::muted(), f.clone(), Theme::muted())));
    lines.push(Line::from(Span::styled(format!("┗{}┛", "━".repeat(bw.saturating_sub(2))), border)));
    lines
}

fn port(what: &str, arrow: &str, other: &str) -> String {
    if what.is_empty() { format!("{arrow} {other}") } else { format!("{what} {arrow} {other}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_model::Component;

    fn text(l: &Line) -> String {
        l.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn grid_with_ports_and_arrows() {
        let c = |n: &str| Component { name: n.into(), new: true, paths: vec![] };
        let design = Design {
            components: vec![c("Cloud Server"), c("LLM"), c("TTS")],
            interfaces: vec![("LLM".into(), "reply(str) -> str".into())],
            links: vec![("Cloud Server".into(), "LLM".into(), "text".into()), ("LLM".into(), "TTS".into(), "reply".into())],
        };
        let b = boxes(&design, |_| Status::Pending, |i| if i == 0 { vec!["server.py".into()] } else { vec![] });
        let out: Vec<String> = lines(&b, &design.links, 80).iter().map(text).collect();
        // 80 cols → 2 boxes per row; every row line has the same width
        assert!(out[0].starts_with("┏ Cloud Server") && out[0].contains("┏ LLM"), "{out:?}");
        assert!(out[1].contains("  text  "), "{out:?}");
        assert!(out[2].contains("────────▶"), "{out:?}");
        assert!(out.iter().any(|l| l.contains("▶ text → LLM")) && out.iter().any(|l| l.contains("◀ text ← Cloud Server")));
        assert!(out.iter().any(|l| l.contains("◇ reply(str) -> str")) && out.iter().any(|l| l.contains("· server.py")));
        let widths: Vec<usize> = out.iter().filter(|l| !l.is_empty()).take(4).map(|l| l.chars().count()).collect();
        assert!(widths.windows(2).all(|w| w[0] == w[1]), "{widths:?}");
        assert!(out.iter().any(|l| l.starts_with("┏ TTS")));
    }
}
