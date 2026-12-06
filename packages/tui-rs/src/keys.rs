//! R7 Keymap: pure key → Action mapping. Tab keys never type into the input.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    None,
    Confirm,
    Permission,
    Question,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Input,
    Chat,
    Files,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    None,
    Complete,
    Menu,
    Connect,
    Sessions,
    Rename,
    AgentModels,
    Cheatsheet,
    Rewind,
    McpAdd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Chat,
    Files,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyContext {
    pub modal: Modal,
    /// true when the chat view is shown (not blueprint / a skill tab)
    pub in_chat: bool,
    pub focus: Focus,
    pub popup: Popup,
    /// usage page is shown (←/→ switch year)
    pub usage: bool,
    /// P7: the diff view is open
    pub diff: bool,
    /// T43: Ctrl+T was pressed; the next key picks a tab
    pub leader: bool,
    /// the prompt is empty (←/→ only switch the usage year then, so they still move the cursor while typing)
    pub input_empty: bool,
    /// a list page (skills, MCP) is shown: ↑↓/Enter act on it while the prompt is empty
    pub list: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    SelectTab(u8),
    Blueprint,
    NextSkill,
    BackToChat,
    Send,
    StopAsk,
    StopAll,
    Confirm(bool),
    Permission(crate::types::Reply),
    QuestionMove(i8),
    QuestionAnswer,
    QuestionReject,
    /// typed text, Space (multi-select toggle) or Backspace in the question dialog
    QuestionInput(KeyEvent),
    ToggleAgent,
    ToggleDetail,
    ScrollChat(i16),
    ScrollFiles(i16),
    Scroll(Pane, i16),
    ScrollEdge(Pane, bool),
    Background,
    OpenMenu,
    Usage,
    Year(i8),
    /// skills overview page
    Skills,
    /// MCP servers page
    Mcp,
    /// auto memory page
    Memory,
    /// next permission mode (normal → ask → accept-edits → read-only)
    CycleMode,
    /// pick a prompt to rewind to (files and conversation)
    Rewind,
    /// Ctrl+V: attach the clipboard image (wl-paste / xclip / pngpaste)
    PasteImage,
    /// list pages: move the selection / act on it
    ListMove(i32),
    ListActivate,
    /// P4: edit the prompt in $EDITOR
    Editor,
    /// P7: select a changed file in the blueprint / open its diff
    SelectFile(i8),
    OpenDiff,
    FocusNext,
    FocusInput,
    PopupMove(i8),
    PopupAccept,
    PopupComplete,
    PopupClose,
    MenuInput(KeyEvent),
    Quit,
    Input(KeyEvent),
    /// T42: insert a line break in the input
    Newline,
    /// T43: Ctrl+T leader armed / cancelled; next tab
    Leader,
    LeaderCancel,
    NextTab,
    /// T44: show the keyboard cheatsheet
    Cheatsheet,
    /// T45: bracketed paste; newlines stay in the prompt instead of sending it
    Paste(String),
}

/// T44: every binding, grouped; the single source for the cheatsheet popup.
pub const CHEATSHEET: &[(&str, &[(&str, &str)])] = &[
    ("Prompt", &[
        ("Enter", "send"),
        ("Ctrl+J  or  \\ then Enter", "new line (also Shift/Alt+Enter where supported)"),
        ("/ or \\ at line start", "skills and commands"),
        ("@path", "attach a file"),
        ("paste", "multi-line text stays in the prompt"),
        ("!command", "run a shell command"),
        ("Ctrl+V", "attach the image on the clipboard; dropping an image file pastes it as @path"),
        ("/loop 5m prompt", "re-send a prompt every interval while idle; /loop stop ends it"),
        ("Ctrl+E", "edit the prompt in $EDITOR"),
        ("Tab / Shift+Tab", "switch bake ⇄ recipe"),
    ]),
    ("Tabs", &[
        ("Ctrl+T then 0–9", "agent tab (0 = main)"),
        ("Ctrl+T then g / u / s / c / f", "blueprint / usage / used skill / chat / focus"),
        ("Ctrl+T then k / m / n", "all skills + session tree / MCP servers / memory notes"),
        ("Ctrl+T then p", "permission mode: normal → ask → accept-edits → read-only"),
        ("Ctrl+T then r", "rewind: pick a prompt, undo it and everything after (files too)"),
        ("Ctrl+N", "next tab (agents → blueprint → usage)"),
        ("Ctrl+G · Ctrl+U · Alt+0–9", "same, where the terminal supports them"),
        ("Esc", "back to chat"),
    ]),
    ("Panes", &[
        ("Ctrl+↑  or  Ctrl+T then f", "focus chat → blueprint (j k scroll, Esc back)"),
        ("[ ] then Enter", "blueprint: pick a changed file, open its diff"),
        ("PgUp / PgDn · mouse wheel", "scroll chat (Shift: blueprint)"),
        ("← / →", "usage page, empty prompt: change year"),
        ("↑↓ · Enter", "skills / MCP page, empty prompt: scroll · connect, disconnect, add preset"),
        ("Ctrl+O", "compact ⇄ full transcript"),
    ]),
    ("Agents", &[
        ("Esc", "stop the agent you are viewing (asks)"),
        ("Ctrl+X", "stop all agents (asks)"),
        ("Ctrl+B", "move running subagents to the background"),
        ("y / a / n", "permission: once / always / reject"),
        ("↑↓ · type · space · Enter", "question: pick an option, type your own, tick (multiple choice), answer"),
    ]),
    ("Menus", &[
        ("Ctrl+P", "menu: models, sessions, connect, theme, …"),
        ("F1  or  Ctrl+T then ?", "this cheatsheet (↑↓ scroll, any other key closes)"),
        ("Ctrl+C twice", "quit"),
    ]),
];

fn digit(c: char) -> Option<u8> {
    c.to_digit(10).map(|d| d as u8)
}

pub fn map_key(key: KeyEvent, ctx: &KeyContext) -> Option<Action> {
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    if ctrl && key.code == KeyCode::Char('c') {
        return Some(Action::Quit);
    }

    match ctx.modal {
        Modal::Confirm => {
            return match key.code {
                KeyCode::Char('y') | KeyCode::Enter => Some(Action::Confirm(true)),
                KeyCode::Char('n') | KeyCode::Esc => Some(Action::Confirm(false)),
                _ => None,
            };
        }
        Modal::Permission => {
            use crate::types::Reply;
            return match key.code {
                KeyCode::Char('y') | KeyCode::Enter => Some(Action::Permission(Reply::Once)),
                KeyCode::Char('a') => Some(Action::Permission(Reply::Always)),
                KeyCode::Char('n') | KeyCode::Esc => Some(Action::Permission(Reply::Reject)),
                _ => None,
            };
        }
        Modal::Question => {
            return match key.code {
                KeyCode::Up => Some(Action::QuestionMove(-1)),
                KeyCode::Down => Some(Action::QuestionMove(1)),
                KeyCode::Enter => Some(Action::QuestionAnswer),
                KeyCode::Esc => Some(Action::QuestionReject),
                KeyCode::Char(_) | KeyCode::Backspace if !ctrl && !alt => Some(Action::QuestionInput(key)),
                _ => None,
            };
        }
        Modal::None => {}
    }

    // T43: the key after Ctrl+T picks a tab
    if ctx.leader {
        return Some(match key.code {
            KeyCode::Char(c) if digit(c).is_some() => Action::SelectTab(digit(c)?),
            KeyCode::Char('g') => Action::Blueprint,
            KeyCode::Char('u') => Action::Usage,
            KeyCode::Char('s') => Action::NextSkill,
            KeyCode::Char('c') => Action::BackToChat,
            KeyCode::Char('f') => Action::FocusNext,
            KeyCode::Char('k') => Action::Skills,
            KeyCode::Char('m') => Action::Mcp,
            KeyCode::Char('n') => Action::Memory,
            KeyCode::Char('p') => Action::CycleMode,
            KeyCode::Char('r') => Action::Rewind,
            KeyCode::Char('?') | KeyCode::Char('h') => Action::Cheatsheet,
            _ => Action::LeaderCancel,
        });
    }

    match ctx.popup {
        Popup::Cheatsheet => {
            return Some(match key.code {
                KeyCode::Up | KeyCode::Char('k') => Action::PopupMove(-1),
                KeyCode::Down | KeyCode::Char('j') => Action::PopupMove(1),
                KeyCode::PageUp => Action::PopupMove(-10),
                KeyCode::PageDown => Action::PopupMove(10),
                _ => Action::PopupClose,
            });
        }
        Popup::Menu | Popup::Connect | Popup::Sessions | Popup::Rename | Popup::AgentModels | Popup::Rewind | Popup::McpAdd => {
            return match key.code {
                KeyCode::Up => Some(Action::PopupMove(-1)),
                KeyCode::Down => Some(Action::PopupMove(1)),
                KeyCode::Enter => Some(Action::PopupAccept),
                KeyCode::Esc => Some(Action::PopupClose),
                _ => Some(Action::MenuInput(key)),
            };
        }
        Popup::Complete => match key.code {
            KeyCode::Up => return Some(Action::PopupMove(-1)),
            KeyCode::Down => return Some(Action::PopupMove(1)),
            KeyCode::Tab => return Some(Action::PopupComplete),
            KeyCode::Enter if !shift && !alt => return Some(Action::PopupAccept),
            KeyCode::Esc => return Some(Action::PopupClose),
            _ => {}
        },
        Popup::None => {}
    }

    // keys that work in every focus
    match key.code {
        KeyCode::Char(c) if (alt || ctrl) && digit(c).is_some() => return Some(Action::SelectTab(digit(c)?)),
        // Ctrl+B = move running subagents to the background (inside tmux press it twice); blueprint is Ctrl+G
        KeyCode::Char('b') if ctrl => return Some(Action::Background),
        KeyCode::Char('p') if ctrl => return Some(Action::OpenMenu),
        KeyCode::Char('g') if ctrl => return Some(Action::Blueprint),
        KeyCode::Char('u') if ctrl => return Some(Action::Usage),
        KeyCode::Char('e') if ctrl => return Some(Action::Editor),
        KeyCode::Char('v') if ctrl => return Some(Action::PasteImage),
        KeyCode::Char('t') if ctrl => return Some(Action::Leader),
        KeyCode::Char('n') if ctrl => return Some(Action::NextTab),
        KeyCode::F(1) => return Some(Action::Cheatsheet),
        KeyCode::Left if ctx.usage && ctx.input_empty => return Some(Action::Year(-1)),
        KeyCode::Right if ctx.usage && ctx.input_empty => return Some(Action::Year(1)),
        KeyCode::Up if ctx.list && ctx.input_empty && !ctrl && ctx.focus == Focus::Input => return Some(Action::ListMove(-1)),
        KeyCode::Down if ctx.list && ctx.input_empty && !ctrl && ctx.focus == Focus::Input => return Some(Action::ListMove(1)),
        KeyCode::Enter if ctx.list && ctx.input_empty && !shift && !alt && !ctrl && ctx.focus == Focus::Input => {
            return Some(Action::ListActivate)
        }
        KeyCode::Up if ctrl => return Some(Action::FocusNext),
        _ => {}
    }

    if ctx.focus != Focus::Input {
        let pane = if ctx.focus == Focus::Chat { Pane::Chat } else { Pane::Files };
        return match key.code {
            KeyCode::Up | KeyCode::Char('k') => Some(Action::Scroll(pane, -1)),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::Scroll(pane, 1)),
            KeyCode::PageUp => Some(Action::Scroll(pane, -10)),
            KeyCode::PageDown => Some(Action::Scroll(pane, 10)),
            KeyCode::Home | KeyCode::Char('g') => Some(Action::ScrollEdge(pane, true)),
            KeyCode::End | KeyCode::Char('G') => Some(Action::ScrollEdge(pane, false)),
            KeyCode::Char(']') | KeyCode::Char('n') if pane == Pane::Files => Some(Action::SelectFile(1)),
            KeyCode::Char('[') | KeyCode::Char('p') if pane == Pane::Files => Some(Action::SelectFile(-1)),
            KeyCode::Enter if pane == Pane::Files && !ctx.diff => Some(Action::OpenDiff),
            KeyCode::Esc if ctx.diff => Some(Action::BackToChat),
            KeyCode::Esc | KeyCode::Char('i') => Some(Action::FocusInput),
            KeyCode::Tab => Some(Action::FocusNext),
            KeyCode::Char('b') if alt => Some(Action::Blueprint),
            KeyCode::Char('x') if ctrl => Some(Action::StopAll),
            _ => None,
        };
    }

    match key.code {
        KeyCode::Char('b') if alt => Some(Action::Blueprint),
        KeyCode::Char('s') if alt => Some(Action::NextSkill),
        KeyCode::Char('x') if ctrl => Some(Action::StopAll),
        KeyCode::Char('o') if ctrl => Some(Action::ToggleDetail),
        // T42: Enter sends; Ctrl+J (LF), Shift/Alt/Ctrl+Enter add a new line (a trailing "\\" too, in Send)
        KeyCode::Enter if !shift && !alt && !ctrl => Some(Action::Send),
        KeyCode::Enter => Some(Action::Newline),
        KeyCode::Char('j') if ctrl => Some(Action::Newline),
        KeyCode::Esc if !ctx.in_chat => Some(Action::BackToChat),
        KeyCode::Esc => Some(Action::StopAsk),
        KeyCode::BackTab => Some(Action::ToggleAgent),
        KeyCode::Tab if !shift => Some(Action::ToggleAgent),
        KeyCode::PageUp if shift => Some(Action::ScrollFiles(-5)),
        KeyCode::PageDown if shift => Some(Action::ScrollFiles(5)),
        KeyCode::PageUp => Some(Action::ScrollChat(-10)),
        KeyCode::PageDown => Some(Action::ScrollChat(10)),
        _ => Some(Action::Input(key)),
    }
}

/// T45: pasted text; ignored under a modal or the cheatsheet so it can't answer a prompt by accident.
pub fn map_paste(text: String, ctx: &KeyContext) -> Option<Action> {
    if text.is_empty() || ctx.popup == Popup::Cheatsheet {
        return None;
    }
    // pasting into a question types the answer
    if ctx.modal == Modal::Question {
        return Some(Action::Paste(text));
    }
    if ctx.modal != Modal::None {
        return None;
    }
    Some(Action::Paste(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Reply;

    fn k(code: KeyCode, m: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, m)
    }
    const CHAT: KeyContext = KeyContext { modal: Modal::None, in_chat: true, focus: Focus::Input, popup: Popup::None, usage: false, diff: false, leader: false, input_empty: true, list: false };

    #[test]
    fn tabs_never_type() {
        assert_eq!(map_key(k(KeyCode::Char('3'), KeyModifiers::ALT), &CHAT), Some(Action::SelectTab(3)));
        assert_eq!(map_key(k(KeyCode::Char('0'), KeyModifiers::CONTROL), &CHAT), Some(Action::SelectTab(0)));
        // plain digits and shifted symbols are text
        assert!(matches!(map_key(k(KeyCode::Char('3'), KeyModifiers::NONE), &CHAT), Some(Action::Input(_))));
        assert!(matches!(map_key(k(KeyCode::Char('!'), KeyModifiers::SHIFT), &CHAT), Some(Action::Input(_))));
    }

    #[test]
    fn enter_and_esc() {
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::NONE), &CHAT), Some(Action::Send));
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::SHIFT), &CHAT), Some(Action::Newline));
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::ALT), &CHAT), Some(Action::Newline));
        assert_eq!(map_key(k(KeyCode::Char('j'), KeyModifiers::CONTROL), &CHAT), Some(Action::Newline));
        assert_eq!(map_key(k(KeyCode::Esc, KeyModifiers::NONE), &CHAT), Some(Action::StopAsk));
        let blueprint = KeyContext { in_chat: false, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Esc, KeyModifiers::NONE), &blueprint), Some(Action::BackToChat));
    }

    #[test]
    fn modals_capture_keys() {
        let confirm = KeyContext { modal: Modal::Confirm, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('y'), KeyModifiers::NONE), &confirm), Some(Action::Confirm(true)));
        assert_eq!(map_key(k(KeyCode::Char('3'), KeyModifiers::ALT), &confirm), None);
        let perm = KeyContext { modal: Modal::Permission, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('a'), KeyModifiers::NONE), &perm), Some(Action::Permission(Reply::Always)));
    }

    #[test]
    fn focus_popups_and_globals() {
        let chat = KeyContext { focus: Focus::Chat, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('j'), KeyModifiers::NONE), &chat), Some(Action::Scroll(Pane::Chat, 1)));
        assert_eq!(map_key(k(KeyCode::Esc, KeyModifiers::NONE), &chat), Some(Action::FocusInput));
        assert_eq!(map_key(k(KeyCode::Char('x'), KeyModifiers::NONE), &chat), None); // no typing while focused
        assert_eq!(map_key(k(KeyCode::Up, KeyModifiers::CONTROL), &CHAT), Some(Action::FocusNext));
        assert_eq!(map_key(k(KeyCode::Char('b'), KeyModifiers::CONTROL), &CHAT), Some(Action::Background));
        assert_eq!(map_key(k(KeyCode::Char('p'), KeyModifiers::CONTROL), &CHAT), Some(Action::OpenMenu));
        assert_eq!(map_key(k(KeyCode::Char('g'), KeyModifiers::CONTROL), &CHAT), Some(Action::Blueprint));
        let complete = KeyContext { popup: Popup::Complete, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Tab, KeyModifiers::NONE), &complete), Some(Action::PopupComplete));
        assert!(matches!(map_key(k(KeyCode::Char('d'), KeyModifiers::NONE), &complete), Some(Action::Input(_))));
        let menu = KeyContext { popup: Popup::Menu, ..CHAT };
        assert!(matches!(map_key(k(KeyCode::Char('m'), KeyModifiers::NONE), &menu), Some(Action::MenuInput(_))));
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::NONE), &menu), Some(Action::PopupAccept));
    }

    #[test]
    fn universal_tab_keys_and_cheatsheet() {
        assert_eq!(map_key(k(KeyCode::Char('t'), KeyModifiers::CONTROL), &CHAT), Some(Action::Leader));
        let leader = KeyContext { leader: true, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('3'), KeyModifiers::NONE), &leader), Some(Action::SelectTab(3)));
        assert_eq!(map_key(k(KeyCode::Char('g'), KeyModifiers::NONE), &leader), Some(Action::Blueprint));
        assert_eq!(map_key(k(KeyCode::Char('?'), KeyModifiers::NONE), &leader), Some(Action::Cheatsheet));
        assert_eq!(map_key(k(KeyCode::Char('x'), KeyModifiers::NONE), &leader), Some(Action::LeaderCancel));
        assert_eq!(map_key(k(KeyCode::Char('n'), KeyModifiers::CONTROL), &CHAT), Some(Action::NextTab));
        assert_eq!(map_key(k(KeyCode::F(1), KeyModifiers::NONE), &CHAT), Some(Action::Cheatsheet));
        let sheet = KeyContext { popup: Popup::Cheatsheet, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('q'), KeyModifiers::NONE), &sheet), Some(Action::PopupClose));
        assert_eq!(map_key(k(KeyCode::Down, KeyModifiers::NONE), &sheet), Some(Action::PopupMove(1)));
    }

    #[test]
    fn blueprint_file_selection_and_diff() {
        let files = KeyContext { focus: Focus::Files, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char(']'), KeyModifiers::NONE), &files), Some(Action::SelectFile(1)));
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::NONE), &files), Some(Action::OpenDiff));
        let diff = KeyContext { focus: Focus::Files, diff: true, in_chat: false, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Esc, KeyModifiers::NONE), &diff), Some(Action::BackToChat));
        assert_eq!(map_key(k(KeyCode::Char('e'), KeyModifiers::CONTROL), &CHAT), Some(Action::Editor));
    }

    #[test]
    fn paste_leader_focus_and_usage_arrows() {
        assert_eq!(map_paste("a\nb".into(), &CHAT), Some(Action::Paste("a\nb".into())));
        let perm = KeyContext { modal: Modal::Permission, ..CHAT };
        assert_eq!(map_paste("y".into(), &perm), None);
        let leader = KeyContext { leader: true, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Char('f'), KeyModifiers::NONE), &leader), Some(Action::FocusNext));
        assert_eq!(map_key(k(KeyCode::Char('k'), KeyModifiers::NONE), &leader), Some(Action::Skills));
        assert_eq!(map_key(k(KeyCode::Char('m'), KeyModifiers::NONE), &leader), Some(Action::Mcp));
        assert_eq!(map_key(k(KeyCode::Char('p'), KeyModifiers::NONE), &leader), Some(Action::CycleMode));
        let list = KeyContext { in_chat: false, list: true, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Down, KeyModifiers::NONE), &list), Some(Action::ListMove(1)));
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::NONE), &list), Some(Action::ListActivate));
        let typing = KeyContext { input_empty: false, ..list };
        assert_eq!(map_key(k(KeyCode::Enter, KeyModifiers::NONE), &typing), Some(Action::Send));
        let usage = KeyContext { usage: true, in_chat: false, ..CHAT };
        assert_eq!(map_key(k(KeyCode::Left, KeyModifiers::NONE), &usage), Some(Action::Year(-1)));
        let typing = KeyContext { input_empty: false, ..usage };
        assert!(matches!(map_key(k(KeyCode::Left, KeyModifiers::NONE), &typing), Some(Action::Input(_))));
    }
}
