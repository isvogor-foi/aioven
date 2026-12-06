//! Status line: agent, tier, model, notices and key hints.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::Theme;
use crate::app::App;
use crate::{budget, derive};

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let tier = budget::tier(&app.store.config, &app.agent).map(|t| t[..1].to_uppercase()).unwrap_or_default();
    let model = derive::model_name(&app.store, &app.root).unwrap_or_default();
    let model = app.model.as_ref().map(|(_, m)| m.clone()).unwrap_or(model);
    // T36: while agents work the left part says who, for how long, and how many subagents help
    let workers = derive::workers(&app.store, &app.tabs(), |_| None);
    let left = match workers.first() {
        Some(w) => {
            let more = workers.len() - 1;
            let extra = if more > 0 { format!(" (+{more} subagent{})", if more > 1 { "s" } else { "" }) } else { String::new() };
            format!(" {} {} working {}{extra}", crate::ui::ticker::spinner(app.now), w.agent, derive::seconds(app.now - w.since))
        }
        None => format!(" {} {tier} {model}", app.agent),
    };
    // a non-default permission mode is always visible
    let left = if app.perm_mode == "normal" { left } else { format!("{left} [{}]", app.perm_mode) };
    let left = match &app.loop_task {
        Some((every, _, _)) => format!("{left} ⟳ every {}", derive::seconds(*every)),
        None => left,
    };
    // most important first; drop from the end until the line fits
    let all = ["⏎ send", "ctrl+j newline", "ctrl+t tabs", "F1 keys", "ctrl+p menu", "/ skills"];
    let room_for_hints = (area.width as usize).saturating_sub(left.chars().count() + 4);
    let mut hints = String::new();
    for h in all {
        let next = if hints.is_empty() { format!(" {h} ") } else { format!("{hints}· {h} ") };
        if next.chars().count() > room_for_hints {
            break;
        }
        hints = next;
    }
    // aioven.statusLine replaces the key hints (F1 still lists the keys)
    let hints = match &app.status_line {
        Some(line) => format!(" {} ", line.chars().take(room_for_hints.saturating_sub(2)).collect::<String>()),
        None => hints,
    };
    let hints = hints.as_str();
    let retry = match app.wait(&app.viewing) {
        w @ derive::Wait::Retry { .. } => Some(derive::label(&w, app.now)),
        _ => None,
    };
    // T43: while Ctrl+T waits for its second key, say which keys are possible
    let leader = app.leader.then(|| "tab: 0-9 agent · g blueprint · u usage · s used skill · k skills · m mcp · n memory · p mode · r rewind · c chat · f focus · ? keys".to_string());
    let notice = leader.or(app.notice.clone()).or(retry).unwrap_or_default();
    let room = (area.width as usize).saturating_sub(left.chars().count() + hints.chars().count() + 3);
    let notice: String = notice.chars().take(room).collect();
    let pad = (area.width as usize).saturating_sub(left.chars().count() + notice.chars().count() + hints.chars().count() + 3);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(left, Style::default().fg(Theme::c().aqua)),
            Span::raw("   "),
            Span::styled(notice, Style::default().fg(if app.leader { Theme::c().aqua } else { Theme::c().red })),
            Span::raw(" ".repeat(pad)),
            Span::styled(hints, Theme::muted()),
        ])),
        area,
    );
}
