//! P10: render tests on ratatui's TestBackend (screen text assertions).

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use crate::api::Api;
use crate::app::{App, View};
use crate::keys::{Action, Focus};
use crate::types::{AgentModel, FileDiff, PermissionRequest, Session};

fn app(root: Option<Session>) -> App {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let api = Api::new(url::Url::parse("http://127.0.0.1:1/").unwrap(), "/tmp/project".into());
    App::new(api, root, tx)
}

fn session(id: &str) -> Session {
    Session { id: id.into(), title: "Fix the oven".into(), ..Default::default() }
}

fn screen(app: &mut App, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| super::render(f, app)).unwrap();
    let buf = t.backend().buffer().clone();
    (0..h).map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>() + "\n").collect()
}

#[test]
fn top_bar_and_status_line() {
    let mut a = app(Some(session("ses_1")));
    let s = screen(&mut a, 160, 30);
    let top = s.lines().next().unwrap();
    assert!(top.contains("0 bake"), "{top}");
    assert!(top.contains("U usage") && top.contains("G blueprint"), "{top}");
    let status = s.lines().last().unwrap();
    assert!(status.contains("⏎ send") && status.contains("ctrl+j newline") && status.contains("ctrl+t tabs"), "{status}");
    assert!(s.contains("BLUEPRINT"));
}

#[test]
fn pending_session_renders_without_root() {
    let mut a = app(None);
    let s = screen(&mut a, 120, 24);
    assert!(s.contains("0 bake"));
    assert!(s.contains("No recipe and no changed files yet."));
}

#[test]
fn permission_dialog() {
    let mut a = app(Some(session("ses_1")));
    a.store.permissions.insert(
        "ses_1".into(),
        vec![PermissionRequest { id: "per_1".into(), session_id: "ses_1".into(), permission: "bash".into(), patterns: vec!["rm -rf build".into()], metadata: None }],
    );
    let s = screen(&mut a, 120, 30);
    assert!(s.contains("PERMISSION") && s.contains("wants permission: bash") && s.contains("rm -rf build"), "{s}");
}

#[test]
fn permission_dialog_previews_an_edit_diff() {
    let mut a = app(Some(session("ses_1")));
    let diff = "Index: src/oven.rs\n===\n--- src/oven.rs\n+++ src/oven.rs\n@@ -1 +1 @@\n-let heat = 180;\n+let heat = 220;";
    a.store.permissions.insert(
        "ses_1".into(),
        vec![PermissionRequest { id: "per_1".into(), session_id: "ses_1".into(), permission: "edit".into(), patterns: vec!["src/oven.rs".into()], metadata: Some(serde_json::json!({ "diff": diff })) }],
    );
    let s = screen(&mut a, 120, 30);
    assert!(s.contains("-let heat = 180;") && s.contains("+let heat = 220;") && !s.contains("Index:"), "{s}");
}

#[test]
fn diff_view_and_file_selection() {
    let mut a = app(Some(session("ses_1")));
    a.store.diffs.insert(
        "ses_1".into(),
        vec![FileDiff {
            file: Some("src/oven.rs".into()),
            additions: 1,
            deletions: 1,
            status: Some("modified".into()),
            patch: Some("--- src/oven.rs\n+++ src/oven.rs\n@@ -1 +1 @@\n-cold\n+hot".into()),
        }],
    );
    a.focus = Focus::Files;
    let s = screen(&mut a, 140, 30);
    assert!(s.contains("[ ] file · ⏎ diff"), "{s}");
    a.update(Action::OpenDiff);
    assert_eq!(a.view, View::Diff("src/oven.rs".into()));
    let s = screen(&mut a, 140, 30);
    assert!(s.contains("DIFF src/oven.rs +1 −1") && s.contains("+hot") && s.contains("-cold"), "{s}");
}

#[test]
fn usage_page_and_theme() {
    let mut a = app(Some(session("ses_1")));
    a.view = View::Usage;
    let s = screen(&mut a, 160, 40);
    assert!(s.contains("USAGE"), "{s}");
    super::Theme::set("light");
    assert_eq!(super::Theme::c(), super::palette("light"));
    super::Theme::set("blue");
}

#[tokio::test]
async fn agents_section_and_models_popup() {
    let mut a = app(Some(session("ses_1")));
    let agent = |name: &str, rec: &str, tier: &str, model: Option<&str>, source: &str| AgentModel {
        name: name.into(),
        mode: "subagent".into(),
        recommended: rec.into(),
        tier: tier.into(),
        model: model.map(str::to_string),
        source: source.into(),
    };
    a.agent_models = vec![
        agent("bake", "medium", "medium", Some("google/gemini-flash"), "default"),
        agent("pantry", "small", "small", Some("gh/gpt-mini"), "tier"),
    ];
    let s = screen(&mut a, 160, 40);
    assert!(s.contains("AGENTS · ctrl+p models"), "{s}");
    assert!(s.contains("bake        M gemini-flash") && s.contains("pantry      S gpt-mini"), "{s}");
    a.update(Action::OpenMenu);
    a.apply_menu(crate::menu::Item::AgentModels);
    a.update(Action::PopupMove(1));
    a.update(Action::PopupAccept);
    let s = screen(&mut a, 160, 40);
    assert!(s.contains("PANTRY MODEL") && s.contains("★ Recommended: small → default model"), "{s}");
}

#[test]
fn working_agent_is_shown_in_chat_status_and_agents() {
    use crate::types::{AssistantMessage, Message, SessionStatus, UserMessage};
    let mut a = app(Some(session("ses_1")));
    a.now = 20_000;
    a.store.status.insert("ses_1".into(), SessionStatus::Busy);
    let user = Message::User(UserMessage { id: "msg_1".into(), session_id: "ses_1".into(), ..Default::default() });
    let mut asst = AssistantMessage { id: "msg_2".into(), session_id: "ses_1".into(), agent: "bake".into(), model_id: "fake".into(), ..Default::default() };
    asst.time.created = 8_000;
    let mut user = user;
    if let Message::User(u) = &mut user {
        u.time.created = 8_000;
    }
    a.store.messages.insert("ses_1".into(), vec![user, Message::Assistant(asst)]);
    a.agent_models = vec![AgentModel { name: "bake".into(), mode: "primary".into(), recommended: "medium".into(), tier: "medium".into(), model: Some("x/fake".into()), source: "tier".into() }];
    let s = screen(&mut a, 170, 40);
    assert!(s.contains("bake · fake — preheating 12s · esc stop"), "{s}");
    assert!(s.lines().last().unwrap().contains("bake working 12s"), "{s}");
    assert!(s.contains("bake        M 12s · fake"), "{s}");
}

#[tokio::test]
async fn cheatsheet_leader_and_backslash_newline() {
    let mut a = app(Some(session("ses_1")));
    a.update(Action::Cheatsheet);
    let s = screen(&mut a, 140, 50);
    assert!(s.contains("KEYBOARD SHORTCUTS") && s.contains("Ctrl+T then 0–9") && s.contains("Ctrl+J"), "{s}");
    a.update(Action::PopupClose);
    a.update(Action::Leader);
    let s = screen(&mut a, 140, 30);
    assert!(s.lines().last().unwrap().contains("tab: 0-9 agent · g blueprint"), "{s}");
    a.update(Action::Blueprint);
    assert!(!a.leader && a.view == View::Blueprint);
    a.update(Action::NextTab);
    assert_eq!(a.view, View::Usage);
    // "\" before the cursor + Enter → new line, nothing sent
    a.update(Action::BackToChat);
    a.input.insert_str("first\\");
    a.update(Action::Send);
    assert_eq!(a.input.lines(), ["first", ""]);
}

#[tokio::test]
async fn cheatsheet_fits_short_screens_and_paste_keeps_newlines() {
    let mut a = app(Some(session("ses_1")));
    a.update(Action::Cheatsheet);
    // 160x30: one column would cut the last group, so it flows into two
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("PROMPT") && s.contains("MENUS") && s.contains("Ctrl+C twice"), "{s}");
    a.update(Action::PopupClose);
    a.update(Action::Paste("line one\r\nline two".into()));
    assert_eq!(a.input.lines(), ["line one", "line two"]);
    // pasting into the menu filter types one line, never the prompt
    a.update(Action::OpenMenu);
    a.update(Action::Paste("the\nme".into()));
    assert_eq!(a.menu_query, "theme");
    assert_eq!(a.input.lines(), ["line one", "line two"]);
}

#[tokio::test]
async fn cheatsheet_scrolls_on_80x24() {
    let mut a = app(Some(session("ses_1")));
    a.update(Action::Cheatsheet);
    let s = screen(&mut a, 80, 24);
    assert!(s.contains("↑↓ scroll") && s.contains("PROMPT") && !s.contains("Ctrl+C twice"), "{s}");
    a.update(Action::PopupMove(50));
    let s = screen(&mut a, 80, 24);
    assert!(s.contains("Ctrl+C twice"), "{s}");
}

#[tokio::test]
async fn skills_page_lists_skills_calls_and_hidden_reasons() {
    let mut a = app(Some(session("ses_1")));
    let skill = |name: &str, location: &str| crate::types::Skill { name: name.into(), location: location.into(), ..Default::default() };
    let mut review = skill("review", "/tmp/project/.claude/skills/review/SKILL.md");
    review.context = Some("fork".into());
    review.skills = vec!["lint".into()];
    review.description = Some("Review the diff".into());
    let mut browser = skill("chrome-browser", "/x/.claude/skills/synced/chrome/SKILL.md");
    browser.incompatible = Some("needs claude in chrome".into());
    a.store.skills = vec![review, skill("lint", "/x/lint/SKILL.md"), browser];
    a.update(Action::Skills);
    assert_eq!(a.view, View::Skills);
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("Skills · 2 available") && s.contains("⑂ fork") && s.contains("project"), "{s}");
    assert!(s.contains("may call ⟶ lint") && s.contains("Review the diff"), "{s}");
    assert!(s.contains("Hidden · 1") && s.contains("needs claude in chrome"), "{s}");
    assert!(s.contains("This session") && s.contains("no skills"), "{s}");
    // scrolling never panics and stays within the content
    a.update(Action::ListMove(1));
    a.update(Action::ListMove(-5));
    assert_eq!(a.list_sel, 0);
    a.update(Action::ListMove(500));
    screen(&mut a, 160, 30);
    assert_eq!(a.list_sel, 1, "clamped to the last toggleable row");
}

#[tokio::test]
async fn skills_page_turns_skills_off_and_back_on() {
    let mut a = app(Some(session("ses_1")));
    let skill = |name: &str| crate::types::Skill { name: name.into(), location: format!("/x/{name}/SKILL.md"), ..Default::default() };
    a.store.skills = vec![skill("lint"), skill("review")];
    a.update(Action::Skills);
    // before the global list arrives, Enter changes nothing
    a.update(Action::ListActivate);
    assert!(a.skills_off.is_empty());
    a.on_net(crate::app::NetMsg::SkillsOff(vec!["morning".into()]));
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("Off · 1") && s.contains("morning"), "{s}");
    assert_eq!(a.skill_toggle_rows(), vec![("lint".to_string(), true), ("review".to_string(), true), ("morning".to_string(), false)]);
    // lint off
    a.update(Action::ListActivate);
    assert_eq!(a.skills_off, vec!["morning".to_string(), "lint".to_string()]);
    assert!(screen(&mut a, 160, 30).contains("Off · 2"));
    // morning back on: rows are now review, morning, lint
    a.update(Action::ListMove(1));
    a.update(Action::ListActivate);
    assert_eq!(a.skills_off, vec!["lint".to_string()]);
}

#[test]
fn mcp_page_shows_status_tools_and_playwright_preset() {
    use crate::types::McpState;
    let mut a = app(Some(session("ses_1")));
    a.view = View::Mcp;
    assert!(screen(&mut a, 160, 30).contains("loading MCP servers"));
    a.mcp = Some((
        [
            ("github".to_string(), McpState { status: "connected".into(), error: None }),
            ("db".to_string(), McpState { status: "failed".into(), error: Some("spawn ENOENT".into()) }),
        ]
        .into(),
        [("github".to_string(), vec!["search_issues".to_string(), "create_issue".to_string()])].into(),
    ));
    a.list_sel = 1;
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("✗ db  failed: spawn ENOENT") && s.contains("● github  connected · 2 tools"), "{s}");
    assert!(s.contains("search_issues · create_issue"), "{s}");
    assert!(s.contains("add playwright") && s.contains("npx -y @playwright/mcp@latest"), "{s}");
    assert!(s.contains("add context7") && s.contains("add chrome-devtools"), "{s}");
    a.update(Action::ListMove(50));
    assert_eq!(a.list_sel, 5, "clamped to the add-server row");
}

#[tokio::test]
async fn permission_mode_cycles_and_shows_in_status() {
    let mut a = app(Some(session("ses_1")));
    assert!(!screen(&mut a, 160, 30).lines().last().unwrap().contains("[ask]"));
    a.update(Action::CycleMode);
    assert_eq!(a.perm_mode, "ask");
    let s = screen(&mut a, 160, 30);
    assert!(s.lines().last().unwrap().contains("[ask]"), "{s}");
    for _ in 0..3 {
        a.update(Action::CycleMode);
    }
    assert_eq!(a.perm_mode, "normal");
}

#[tokio::test]
async fn rewind_picker_lists_prompts_and_restores_the_chosen_one() {
    let mut a = app(Some(session("ses_1")));
    let ev = |json: &str| crate::types::Event::parse(json).expect("event parses");
    for (id, at, text) in [("m1", 1, "first prompt"), ("m2", 2, "second prompt")] {
        crate::store::apply(&mut a.store, ev(&format!(r#"{{"type":"message.updated","properties":{{"sessionID":"ses_1","info":{{"id":"{id}","sessionID":"ses_1","role":"user","time":{{"created":{at}}},"agent":"bake"}}}}}}"#)));
        crate::store::apply(&mut a.store, ev(&format!(r#"{{"type":"message.part.updated","properties":{{"sessionID":"ses_1","part":{{"id":"p{id}","messageID":"{id}","sessionID":"ses_1","type":"text","text":"{text}"}}}}}}"#)));
    }
    a.update(Action::Rewind);
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("REWIND") && s.contains("second prompt") && s.contains("first prompt") && s.contains("2 back"), "{s}");
    a.update(Action::PopupMove(1));
    a.update(Action::PopupAccept);
    assert!(a.rewind.is_none());
    assert_eq!(a.input_text(), "first prompt");
}

#[tokio::test]
async fn bell_rings_when_the_root_session_finishes_but_not_when_already_idle() {
    let mut a = app(Some(session("ses_1")));
    let status = |s: &str| crate::types::Event::parse(&format!(r#"{{"type":"session.status","properties":{{"sessionID":"ses_1","status":{{"type":"{s}"}}}}}}"#)).expect("parses");
    a.on_event(status("idle"));
    assert!(!a.bell);
    a.on_event(status("busy"));
    assert!(!a.bell);
    a.on_event(status("idle"));
    assert!(a.bell);
}

#[test]
fn token_panel_shows_dollars_when_the_provider_prices_the_model() {
    let mut a = app(Some(session("ses_1")));
    let ev = crate::types::Event::parse(r#"{"type":"message.updated","properties":{"sessionID":"ses_1","info":{"id":"m1","sessionID":"ses_1","role":"assistant","time":{"created":1},"agent":"bake","cost":0.4213,"tokens":{"input":1000,"output":200,"reasoning":0,"cache":{"read":0,"write":0}}}}}"#).expect("parses");
    crate::store::apply(&mut a.store, ev);
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("· $0.42"), "{s}");
    assert_eq!(crate::derive::dollars(0.0031), "$0.0031");
}

#[test]
fn changing_the_model_mid_session_warns_about_the_cache() {
    let mut a = app(Some(session("ses_1")));
    assert_eq!(a.cache_cost_note(), "");
    let ev = crate::types::Event::parse(r#"{"type":"message.updated","properties":{"sessionID":"ses_1","info":{"id":"m1","sessionID":"ses_1","role":"assistant","time":{"created":1},"agent":"bake","tokens":{"input":2000,"output":10,"reasoning":0,"cache":{"read":40000,"write":0}}}}}"#).expect("parses");
    crate::store::apply(&mut a.store, ev);
    assert!(a.cache_cost_note().contains("re-reads ~42"), "{}", a.cache_cost_note());
}

#[tokio::test]
async fn status_line_command_output_replaces_the_hints() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut a = App::new(Api::new(url::Url::parse("http://127.0.0.1:1/").unwrap(), "/tmp".into()), Some(session("ses_1")), tx);
    a.store.config = serde_json::json!({ "aioven": { "statusLine": { "command": "jq -r '\"⎇ \" + .agent' 2>/dev/null || echo fallback" } } });
    assert_eq!(a.status_line_input()["agent"], "bake");
    a.status_line_tick();
    for _ in 0..50 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        while let Ok(msg) = rx.try_recv() {
            a.on_net(msg);
        }
        if a.status_line.is_some() {
            break;
        }
    }
    let line = a.status_line.clone().expect("status line ran");
    assert!(line == "⎇ bake" || line == "fallback", "{line}");
    let s = screen(&mut a, 160, 30);
    assert!(s.contains(&line) && !s.contains("ctrl+p menu"), "{s}");
}

#[test]
fn memory_page_shows_folder_index_and_notes() {
    let mut a = app(Some(session("ses_1")));
    a.view = View::Memory;
    assert!(screen(&mut a, 160, 30).contains("loading memory"));
    a.memory = Some(crate::overview::Memory { dir: "/d/memory/p1".into(), index: String::new(), notes: vec![] });
    assert!(screen(&mut a, 160, 30).contains("nothing remembered yet"));
    a.memory = Some(crate::overview::Memory {
        dir: "/d/memory/p1".into(),
        index: "- [Tabs](tabs.md) — prefers tabs".into(),
        notes: vec![("tabs.md".into(), "---\nname: tabs\n---\nThe user prefers tabs.".into())],
    });
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("/d/memory/p1") && s.contains("prefers tabs") && s.contains("Notes · 1") && s.contains("The user prefers tabs."), "{s}");
}

#[tokio::test]
async fn loop_command_schedules_shows_and_stops() {
    assert_eq!(crate::app::parse_interval("30s"), Some(30_000));
    assert_eq!(crate::app::parse_interval("5m"), Some(300_000));
    assert_eq!(crate::app::parse_interval("2h"), Some(7_200_000));
    assert_eq!(crate::app::parse_interval("5"), None);
    assert_eq!(crate::app::parse_interval("5d"), None);

    let mut a = app(Some(session("ses_1")));
    a.set_input("/loop 5m check the CI");
    a.update(Action::Send);
    assert_eq!(a.loop_task.as_ref().map(|t| (t.0, t.1.clone())), Some((300_000, "check the CI".to_string())));
    assert!(screen(&mut a, 160, 30).contains("⟳ every 5m"));
    // due now and idle: it fires and schedules the next run
    a.tick();
    assert!(a.loop_task.as_ref().is_some_and(|t| t.2 > crate::app::now_ms() + 290_000));
    a.set_input("/loop stop");
    a.update(Action::Send);
    assert!(a.loop_task.is_none());
    a.set_input("/loop 3s x");
    a.update(Action::Send);
    assert_eq!(a.loop_task.as_ref().map(|t| t.0), Some(10_000), "at least 10s");
}

#[tokio::test]
async fn a_dropped_image_path_becomes_a_mention() {
    let file = std::env::temp_dir().join(format!("aioven-drop-{}.png", std::process::id()));
    std::fs::write(&file, b"\x89PNG").unwrap();
    let p = file.display().to_string();
    assert_eq!(crate::app::dropped_file(&p), Some(p.clone()));
    assert_eq!(crate::app::dropped_file(&format!("'{p}'")), Some(p.clone()));
    assert_eq!(crate::app::dropped_file(&format!("file://{p}\n")), Some(p.clone()));
    assert_eq!(crate::app::dropped_file("just some text"), None);
    assert_eq!(crate::app::dropped_file("/no/such/file.png"), None);
    let mut a = app(Some(session("ses_1")));
    a.update(Action::Paste(p.clone()));
    assert_eq!(a.input_text(), format!("@{p} "));
    assert_eq!(
        crate::keys::map_key(crossterm::event::KeyEvent::new(crossterm::event::KeyCode::Char('v'), crossterm::event::KeyModifiers::CONTROL), &a.key_context()),
        Some(Action::PasteImage)
    );
}

#[tokio::test]
async fn mcp_add_form_parses_command_or_url_and_saves_globally() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    assert_eq!(crate::app::parse_mcp_add("ctx npx -y @upstash/context7-mcp"), Some(("ctx".into(), serde_json::json!({ "type": "local", "command": ["npx", "-y", "@upstash/context7-mcp"] }))));
    assert_eq!(crate::app::parse_mcp_add("gh https://api.example.com/mcp"), Some(("gh".into(), serde_json::json!({ "type": "remote", "url": "https://api.example.com/mcp" }))));
    assert_eq!(crate::app::parse_mcp_add("lonely"), None);
    assert_eq!(crate::app::parse_mcp_add("bad/name cmd"), None);

    let mut a = app(Some(session("ses_1")));
    a.view = View::Mcp;
    a.mcp = Some((Default::default(), Default::default()));
    let last = a.mcp_entries().len() - 1;
    assert!(matches!(a.mcp_entries()[last], crate::app::McpEntry::Add));
    a.list_sel = last;
    assert!(screen(&mut a, 160, 30).contains("+ add a server"));
    a.update(Action::ListActivate);
    assert_eq!(a.mcp_add, Some(String::new()));
    a.update(Action::Paste("ctx npx -y pk".into()));
    a.update(Action::MenuInput(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE)));
    let s = screen(&mut a, 160, 30);
    assert!(s.contains("ADD MCP SERVER (global config)") && s.contains("ctx npx -y pkg"), "{s}");
    a.update(Action::PopupAccept);
    assert!(a.mcp_add.is_none());
    assert!(a.notice.as_deref().is_some_and(|n| n.contains("adding ctx to your global config")), "{:?}", a.notice);
}

#[tokio::test]
async fn question_dialog_answers_every_question_with_options_typing_and_ticks() {
    use crate::types::{QuestionInfo, QuestionOption, QuestionRequest};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let opt = |l: &str| QuestionOption { label: l.into(), description: "a fairly long description that makes the option wrap in the dialog".into() };
    let long = "Which of these approaches should the oven use for the crust, given that the dough was proofed overnight and the stone is cold? ".repeat(2);
    let mut a = app(Some(session("ses_1")));
    a.store.questions.insert(
        "ses_1".into(),
        vec![QuestionRequest {
            id: "que_1".into(),
            session_id: "ses_1".into(),
            questions: vec![
                QuestionInfo { question: long.clone(), header: "Crust".into(), options: vec![opt("Thin"), opt("Thick")], ..Default::default() },
                QuestionInfo { question: "Name it".into(), header: "Name".into(), options: vec![opt("Margherita")], ..Default::default() },
                QuestionInfo { question: "Toppings".into(), header: "Toppings".into(), options: vec![opt("Basil"), opt("Olives"), opt("Chili")], multiple: Some(true), custom: Some(false) },
            ],
        }],
    );
    let key = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
    let ctx = a.key_context();
    assert_eq!(crate::keys::map_key(key(KeyCode::Char('x')), &ctx), Some(Action::QuestionInput(key(KeyCode::Char('x')))));

    // long text wraps: the key hints (last line) must still be on screen
    let s = screen(&mut a, 120, 40);
    assert!(s.contains("question 1 of 3") && s.contains("Thick") && s.contains("type your own answer") && s.contains("next"), "{s}");

    // 1: pick the second option
    a.update(Action::QuestionMove(1));
    a.update(Action::QuestionAnswer);
    // 2: type an answer (typing jumps to the custom row), with a typo fixed
    a.update(Action::Paste("Diavolx".into()));
    a.update(Action::QuestionInput(key(KeyCode::Backspace)));
    a.update(Action::QuestionInput(key(KeyCode::Char('a'))));
    assert!(screen(&mut a, 120, 40).contains("Diavola▏"));
    a.update(Action::QuestionAnswer);
    // 3: multiple choice, no typing allowed: tick two, typed letters are ignored
    a.update(Action::QuestionInput(key(KeyCode::Char(' '))));
    a.update(Action::QuestionMove(2));
    a.update(Action::QuestionInput(key(KeyCode::Char(' '))));
    a.update(Action::QuestionInput(key(KeyCode::Char('z'))));
    let s = screen(&mut a, 120, 40);
    assert!(s.contains("question 3 of 3") && s.contains("[x] Basil") && s.contains("[ ] Olives") && s.contains("[x] Chili") && !s.contains("type your own"), "{s}");
    assert_eq!(a.question_draft.answers, vec![vec!["Thick".to_string()], vec!["Diavola".to_string()]]);
    a.update(Action::QuestionAnswer);
    assert!(a.pending_question().is_none(), "answered requests leave the dialog");
    assert_eq!(a.question_draft, Default::default());
}

#[tokio::test]
async fn question_dialog_needs_an_answer_and_esc_dismisses() {
    use crate::types::{QuestionInfo, QuestionRequest};
    let mut a = app(Some(session("ses_1")));
    a.store.questions.insert(
        "ses_1".into(),
        vec![QuestionRequest { id: "que_1".into(), session_id: "ses_1".into(), questions: vec![QuestionInfo { question: "Free text?".into(), ..Default::default() }] }],
    );
    a.update(Action::QuestionAnswer);
    assert!(a.pending_question().is_some(), "an empty typed answer is not sent");
    a.update(Action::QuestionReject);
    assert!(a.pending_question().is_none());
}

#[tokio::test]
async fn resume_opens_the_session_picker() {
    let mut a = app(Some(session("ses_1")));
    a.update(Action::Paste("/resume".into()));
    a.update(Action::Send);
    assert!(a.sessions_popup.is_some(), "/resume opens the past-sessions picker");
}
