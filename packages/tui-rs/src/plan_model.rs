//! R5 PlanModel: components of the approved recipe and the files they change
//! (port of the tested TS `plan-model.ts`, U7 bullet format).

use crate::types::{FileDiff, Todo};

#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    pub name: String,
    pub new: bool,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    InProgress,
    Completed,
}

/// `- **Name** (new|reuse) — paths: a.ts, b/ — responsibility`, inside a `### Components` section.
/// T31: a design from any markdown: components, interfaces (component, signature) and links (from, to, what).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Design {
    pub components: Vec<Component>,
    pub interfaces: Vec<(String, String)>,
    pub links: Vec<(String, String, String)>,
}

impl Design {
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

/// The recipe format: `### Components` / `### Interfaces` / `### Communication`.
pub fn design(markdown: &str) -> Design {
    Design { components: parse_plan(markdown), interfaces: parse_interfaces(markdown), links: parse_communication(markdown) }
}

/// T31: the first ```mermaid graph/flowchart block → components (node labels) and links (edges with labels).
pub fn mermaid(markdown: &str) -> Design {
    let mut lines = markdown.lines().skip_while(|l| !l.trim_start().starts_with("```mermaid"));
    lines.next();
    let body: Vec<&str> = lines.take_while(|l| !l.trim_start().starts_with("```")).collect();
    if !body.iter().any(|l| {
        let t = l.trim_start();
        t.starts_with("graph") || t.starts_with("flowchart")
    }) {
        return Design::default();
    }
    let mut labels: Vec<(String, String)> = Vec::new(); // (id, label) in order of appearance
    let mut edges: Vec<(String, String, String)> = Vec::new();
    for raw in body {
        let line = raw.trim().trim_end_matches(';');
        let skip = ["graph", "flowchart", "subgraph", "end", "style", "classDef", "class ", "click", "%%", "linkStyle", "direction"];
        if line.is_empty() || skip.iter().any(|k| line.starts_with(k)) {
            continue;
        }
        let mut rest = line;
        let mut prev: Option<String> = None;
        let mut label = String::new();
        loop {
            let Some((id, text, after)) = node(rest) else { break };
            if !labels.iter().any(|(i, _)| *i == id) {
                labels.push((id.clone(), text.unwrap_or_else(|| id.clone())));
            } else if let Some(t) = text {
                if let Some(entry) = labels.iter_mut().find(|(i, _)| *i == id) {
                    entry.1 = t;
                }
            }
            if let Some(p) = prev.take() {
                edges.push((p, id.clone(), std::mem::take(&mut label)));
            }
            let Some((what, after)) = edge(after) else { break };
            label = what;
            prev = Some(id);
            rest = after;
        }
    }
    let name = |id: &str| labels.iter().find(|(i, _)| i == id).map(|(_, l)| l.clone()).unwrap_or_else(|| id.to_string());
    Design {
        components: labels.iter().map(|(_, l)| Component { name: l.clone(), new: true, paths: vec![] }).collect(),
        interfaces: vec![],
        links: edges.iter().map(|(a, b, w)| (name(a), name(b), w.clone())).collect(),
    }
}

/// `ID`, `ID[Label]`, `ID(Label)`, `ID((Label))`, `ID{Label}`, `ID>Label]` at the start → (id, label, rest).
fn node(s: &str) -> Option<(String, Option<String>, &str)> {
    let s = s.trim_start();
    let end = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let (id, rest) = s.split_at(end);
    let close = match rest.chars().next() {
        Some('[') => ']',
        Some('(') => ')',
        Some('{') => '}',
        Some('>') => ']',
        _ => return Some((id.to_string(), None, rest)),
    };
    let open_len = rest.chars().take_while(|c| "[({>".contains(*c)).count();
    let inner = &rest[open_len..];
    let stop = inner.find(close)?;
    let label = inner[..stop].trim().trim_matches('"').to_string();
    let after = inner[stop..].trim_start_matches([']', ')', '}']);
    Some((id.to_string(), Some(label), after))
}

/// An edge at the start: `-->`, `---`, `-.->`, `==>`, `-- text -->`, `-->|text|` → (label, rest).
fn edge(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    if !(s.starts_with('-') || s.starts_with('=') || s.starts_with('<')) {
        return None;
    }
    let ends = ["-->", "==>", ".->", "---", "--o", "--x"];
    // the arrow end is the earliest end marker that follows the opening dashes
    let open = s.chars().take_while(|c| "-=.<".contains(*c)).count();
    let (at, len) = ends.iter().filter_map(|e| s[open.saturating_sub(3).min(s.len())..].find(e).map(|i| (i + open.saturating_sub(3).min(s.len()), e.len()))).min()?;
    let mut label = s[..at].trim_start_matches(['-', '=', '.', '<']).trim().to_string();
    let mut rest = s[at + len..].trim_start_matches(['-', '>', '=']);
    if let Some(r) = rest.trim_start().strip_prefix('|') {
        let (t, after) = r.split_once('|')?;
        label = t.trim().to_string();
        rest = after;
    }
    Some((label.trim_matches('"').to_string(), rest))
}

pub fn parse_plan(markdown: &str) -> Vec<Component> {
    // T40: a "components" section, else an "architecture" one (chat designs); only top-level bullets are components
    let components = |word| -> Vec<Component> {
        section(markdown, word).into_iter().filter(|l| l.len() - l.trim_start().len() <= 1).filter_map(parse_bullet).collect()
    };
    match components("component") {
        c if !c.is_empty() => c,
        _ => components("architecture"),
    }
}

/// Heading level of a line: `#`–`######` → 1–6; a whole-line bold label (`**Components**`, `**1. Architecture:**`,
/// `1. **Components:**`) → 3 (T40: chat designs often use these instead of markdown headings).
fn heading_level(line: &str) -> Option<usize> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return Some(hashes);
    }
    let t = line.trim();
    let t = t.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(". ").trim_start();
    let whole_bold = t.len() > 4 && t.starts_with("**") && (t.ends_with("**") || t.ends_with("**:") || t.ends_with(":**"));
    // a bullet ("- **x**", "* **x**") is a list item, not a heading
    let bullet = ["- ", "* "].iter().any(|b| line.trim_start().starts_with(b));
    (whole_bold && !bullet).then_some(3)
}

/// Lines of the first heading section (markdown or bold label) whose heading contains `word`.
fn section<'a>(markdown: &'a str, word: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = markdown.lines().collect();
    let Some(start) = lines.iter().position(|l| heading_level(l).is_some_and(|h| h >= 2) && l.to_lowercase().contains(word)) else {
        return vec![];
    };
    let lvl = heading_level(lines[start]).unwrap_or(3);
    lines[start + 1..].iter().copied().take_while(|l| !heading_level(l).is_some_and(|h| h <= lvl)).collect()
}

/// `- **Component**: `signature`` bullets of the `### Interfaces` section → (component, signature).
pub fn parse_interfaces(markdown: &str) -> Vec<(String, String)> {
    section(markdown, "interfaces")
        .into_iter()
        .filter_map(|l| {
            let rest = l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* "))?;
            let rest = rest.strip_prefix("**")?;
            let (name, rest) = rest.split_once("**")?;
            let sig = rest.trim_start().strip_prefix(':')?.trim().trim_matches('`').trim();
            (!sig.is_empty()).then(|| (name.trim().to_string(), sig.to_string()))
        })
        .collect()
}

/// `- From → To: what (kind)` bullets of the `### Communication` section → (from, to, what).
pub fn parse_communication(markdown: &str) -> Vec<(String, String, String)> {
    section(markdown, "communication")
        .into_iter()
        .filter_map(|l| {
            let rest = l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* "))?;
            let (from, rest) = rest.split_once('→').or_else(|| rest.split_once("->"))?;
            let (to, what) = rest.split_once(':')?;
            Some((from.trim().trim_matches('*').to_string(), to.trim().trim_matches('*').to_string(), what.trim().to_string()))
        })
        .collect()
}

fn parse_bullet(line: &str) -> Option<Component> {
    let rest = line.trim_start().strip_prefix("- ").or_else(|| line.trim_start().strip_prefix("* "))?;
    let rest = rest.trim_start().strip_prefix("**")?;
    let (name, rest) = rest.split_once("**")?;
    let name = name.trim().trim_end_matches(':').trim();
    // T31: kind and paths are optional (designs written in chat often leave them out)
    let (new, rest) = match rest.trim_start().strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((kind, rest)) if kind.eq_ignore_ascii_case("reuse") => (false, rest),
        Some((kind, rest)) if kind.eq_ignore_ascii_case("new") => (true, rest),
        _ => (true, rest),
    };
    if name.is_empty() {
        return None;
    }
    let rest = rest.trim_start().trim_start_matches([':', '—', '–', '-']).trim_start();
    let lower = rest.to_lowercase();
    let after = if lower.starts_with("paths:") {
        &rest[6..]
    } else if lower.starts_with("path:") {
        &rest[5..]
    } else {
        return Some(Component { name: name.to_string(), new, paths: vec![] });
    };
    // paths run until the next " — " (or " - ") separator
    let paths_text = [" — ", " – ", " - "].iter().filter_map(|sep| after.find(sep)).min().map_or(after, |i| &after[..i]);
    let paths = paths_text
        .split(',')
        .map(|p| p.trim().trim_matches('`').to_string())
        .filter(|p| !p.is_empty())
        .collect();
    Some(Component { name: name.to_string(), new, paths })
}

fn covers(path: &str, file: &str) -> bool {
    let dir = path.trim_end_matches('/');
    file == dir || file.starts_with(&format!("{dir}/"))
}

/// Files grouped by the first component whose path equals or contains them; the rest is "other".
pub fn assign<'a>(components: &[Component], files: &'a [FileDiff]) -> (Vec<Vec<&'a FileDiff>>, Vec<&'a FileDiff>) {
    let mut by = vec![Vec::new(); components.len()];
    let mut other = Vec::new();
    for f in files {
        let Some(name) = f.file.as_deref() else { continue };
        match components.iter().position(|c| c.paths.iter().any(|p| covers(p, name))) {
            Some(i) => by[i].push(f),
            None => other.push(f),
        }
    }
    (by, other)
}

pub fn status(component: &Component, todos: &[Todo]) -> Status {
    let name = component.name.to_lowercase();
    let mine: Vec<&Todo> = todos.iter().filter(|t| t.content.to_lowercase().contains(&name)).collect();
    if mine.iter().any(|t| t.status == "in_progress") {
        return Status::InProgress;
    }
    if !mine.is_empty() && mine.iter().all(|t| t.status == "completed" || t.status == "cancelled") {
        return Status::Completed;
    }
    Status::Pending
}

/// No recipe: one component per package (packages/<name>) or top-level folder.
pub fn infer(files: &[FileDiff]) -> Vec<Component> {
    let mut out: Vec<Component> = Vec::new();
    for f in files.iter().filter_map(|f| f.file.as_deref()) {
        let parts: Vec<&str> = f.split('/').collect();
        let prefix = if parts[0] == "packages" && parts.len() > 2 {
            format!("packages/{}", parts[1])
        } else if parts.len() > 1 {
            parts[0].to_string()
        } else {
            ".".into()
        };
        if out.iter().any(|c| c.paths.first().map(String::as_str) == Some(prefix.as_str()) || (prefix == "." && c.paths.is_empty())) {
            continue;
        }
        out.push(if prefix == "." {
            Component { name: "project root".into(), new: false, paths: vec![] }
        } else {
            Component { name: prefix.clone(), new: false, paths: vec![prefix] }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_nodes_and_labelled_edges() {
        let md = "text\n```mermaid\ngraph TD\n    subgraph Net\n    A[User Device (Phone/PC)] -- Audio Stream --> B(Cloud Server)\n    B -->|text| C{LLM}\n    C --> D((TTS))\n    E[ESP32 Mic] -.-> B\n    end\n```";
        let d = mermaid(md);
        let names: Vec<&str> = d.components.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["User Device (Phone/PC)", "Cloud Server", "LLM", "TTS", "ESP32 Mic"]);
        assert_eq!(d.links[0], ("User Device (Phone/PC)".into(), "Cloud Server".into(), "Audio Stream".into()));
        assert_eq!(d.links[1], ("Cloud Server".into(), "LLM".into(), "text".into()));
        assert_eq!(d.links[2].2, "");
        assert_eq!(d.links[3].0, "ESP32 Mic");
        assert!(mermaid("no diagram").is_empty());
    }

    #[test]
    fn bold_architecture_heading_from_chat() {
        let md = "Here's a plan:\n\n**1. System Architecture Proposal:**\n\n*   **ESP32 (Edge Device):**\n    *   **Role:** Audio capture\n*   **Backend Server (Local/Cloud):**\n    *   **Role:** STT\n\n**2. Key Components and Data Flow:**\n\n1. **User Speaks:** you talk";
        let names: Vec<String> = parse_plan(md).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["ESP32 (Edge Device)", "Backend Server (Local/Cloud)"]);
        // a recipe's "## Architecture" with "### Components" uses the components subsection, not the interface bullets
        let recipe = "## Architecture\n### Components\n- **Api** (new) — paths: src/api — x\n### Interfaces\n- **Api**: `get()`";
        assert_eq!(parse_plan(recipe).len(), 1);
    }

    #[test]
    fn lenient_component_bullets() {
        let md = "### Components\n- **Cloud Server** — Flask app\n- **ESP32:** firmware\n- **Api** (reuse) — paths: src/api — calls";
        let c = parse_plan(md);
        assert_eq!(c.iter().map(|c| (c.name.as_str(), c.new)).collect::<Vec<_>>(), [("Cloud Server", true), ("ESP32", true), ("Api", false)]);
        assert_eq!(c[2].paths, ["src/api"]);
    }

    const PLAN: &str = "# Retry\n\n## Architecture\n### Components\n- **RetryPolicy** (new) — paths: src/retry.ts — backoff\n- **FetchClient** (reuse) — paths: `src/client.ts`, src/http/ — calls retry\n* **ClientTests** (new) - paths: test/client.test.ts - tests\n- not a component\n\n### Interfaces\n- **Ignored** (new) — paths: x.ts — no\n";

    fn diff(f: &str) -> FileDiff {
        FileDiff { file: Some(f.into()), additions: 1, ..Default::default() }
    }

    #[test]
    fn parses_components_section_only() {
        let c = parse_plan(PLAN);
        assert_eq!(c.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["RetryPolicy", "FetchClient", "ClientTests"]);
        assert_eq!(c[1].paths, ["src/client.ts", "src/http/"]);
        assert!(c[0].new && !c[1].new);
        assert!(parse_plan("# x\n- **X** (new) — paths: a").is_empty());
    }

    #[test]
    fn assigns_files() {
        let c = parse_plan(PLAN);
        let files = [diff("src/retry.ts"), diff("src/http/agent.ts"), diff("src/httpx.ts"), diff("bun.lock")];
        let (by, other) = assign(&c, &files);
        assert_eq!(by[0].len(), 1);
        assert_eq!(by[1][0].file.as_deref(), Some("src/http/agent.ts"));
        assert!(by[2].is_empty());
        assert_eq!(other.len(), 2);
    }

    #[test]
    fn interfaces_and_communication() {
        let md = "## Architecture\n### Components\n- **A** (new) — paths: a.rs — x\n### Interfaces\n- **A**: `fn run(x: u8) -> Result<()>`\n- **A**: `event Done`\n- not one\n### Communication\n- A → B: run request (async)\n- **B** -> C: result (event)\n## Steps\n- **A**: `ignored`\n";
        assert_eq!(parse_interfaces(md), [("A".to_string(), "fn run(x: u8) -> Result<()>".to_string()), ("A".to_string(), "event Done".to_string())]);
        assert_eq!(parse_communication(md), [
            ("A".to_string(), "B".to_string(), "run request (async)".to_string()),
            ("B".to_string(), "C".to_string(), "result (event)".to_string()),
        ]);
    }

    #[test]
    fn status_and_infer() {
        let c = Component { name: "RetryPolicy".into(), new: true, paths: vec![] };
        let t = |c: &str, s: &str| Todo { content: c.into(), status: s.into() };
        assert_eq!(status(&c, &[]), Status::Pending);
        assert_eq!(status(&c, &[t("build retrypolicy", "in_progress")]), Status::InProgress);
        assert_eq!(status(&c, &[t("RetryPolicy", "completed")]), Status::Completed);
        let names: Vec<String> = infer(&[diff("packages/tui/a.ts"), diff("packages/tui/b.ts"), diff("src/x.ts"), diff("README.md")]).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["packages/tui", "src", "project root"]);
    }
}
