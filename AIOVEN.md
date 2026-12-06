# AIOven

AIOven is a fork of OpenCode that works more like Claude Code: one main agent writes the code, small read-only subagents help it, and a right-hand panel shows what every agent is doing and how many tokens it has used.

Install from this checkout with `bin/aioven-install` (needs bun and Rust). It installs the dependencies, builds the terminal client and links `~/.local/bin/aioven`. Then run `aioven [project-path]`. The launcher rebuilds the terminal client by itself when its sources change.

A new session is created only when you send the first prompt, so starting and quitting leaves nothing behind.

## Loops

`/loop 5m <prompt>` sends the prompt now and again every 5 minutes, but only while the session is idle and no permission or question is waiting. Use `s`, `m` or `h` (minimum 10 s); slash commands work too (`/loop 10m /review`). `/loop stop` ends it. The status bar shows `⟳ every 5m` while it runs. It lasts while the terminal is open.

## Headless (CI)

`aioven -p "prompt"` runs one prompt without the screen and prints the answer (same as `aioven run`). Options:
- `--format json`: stream every event as JSON lines.
- `--schema '<JSON Schema>'` (or a path to a schema file): the agent must answer with matching JSON, which is printed to stdout (exit 1 if it produces none). Example: `aioven -p "Did the tests pass?" --schema '{"type":"object","properties":{"pass":{"type":"boolean"}},"required":["pass"]}' </dev/null`.
- `--dangerously-skip-permissions`: auto-approve permission requests.

Piped stdin is added to the prompt, so in CI close it with `</dev/null` when there is nothing to pipe.

A GitHub Actions step (after checking out this repo into `aioven/` and installing bun; not yet run on GitHub):

```yaml
- name: Review with AIOven
  env:
    ANTHROPIC_API_KEY: ${{ secrets.ANTHROPIC_API_KEY }}
  run: |
    aioven/bin/aioven -p "Review the diff against origin/main with the code-review skill. Fail on critical findings." \
      --dangerously-skip-permissions \
      --schema '{"type":"object","properties":{"critical":{"type":"integer"},"summary":{"type":"string"}},"required":["critical","summary"]}' \
      </dev/null > review.json
    jq -e '.critical == 0' review.json
```

**Telemetry:** set `OTEL_EXPORTER_OTLP_ENDPOINT=http://collector:4318` (plus `OTEL_EXPORTER_OTLP_HEADERS` and `OTEL_RESOURCE_ATTRIBUTES` if needed) to send traces and logs over OTLP/HTTP. Spans include sessions, tool calls and model requests.

## Screen (Ratatui client, default)

`aioven` starts the Ratatui client (`packages/tui-rs`); the old OpenTUI interface was removed. `aioven run "…"` (one-shot, scripts) and `aioven --mini` still use run mode.

Options: `aioven [dir] [-s <id> | -c] [--model provider/model] [--agent bake|recipe] [--prompt text]`, `aioven attach <url>`.

- **Top bar:** one tab per agent (`0` = main, `1`–`9` = subagents) with live status, then the skills used in the session, then `U usage` and `G blueprint` (Ctrl+G).
- **Middle:** the blueprint on top (recipe components, their interfaces, changed files, communication), chat of the selected tab below. Tool calls show as one line each.
- **Sidebar:** tokens burned per agent against its budget, total and cache hit, running tasks, recipe progress and ETA.
- **Bottom:** the input box (shows the current main agent) and a status line.

**Right bar:** AGENTS lists the 6 agents with their size (S/M/L) and model, always visible. The dot is lit while an agent runs. The size letter is green when it's the recommended size and yellow when you changed it. A dimmed model means the agent uses your default model (subagents use their parent's). Below it are TOKENS BURNED and RUNNING.

## Keys

Every action has a key made of Enter, Esc, F1 or Ctrl+letter, which works in every terminal, WSL / Windows Terminal included. **F1** shows all of them.

| Key | Action |
|---|---|
| Enter | send |
| Ctrl+J, or `\` then Enter | new line (Shift/Alt+Enter also work where the terminal reports them) |
| Ctrl+T then `0`–`9` | open agent tab N (0 = main) |
| Ctrl+T then `g` / `u` / `s` / `c` / `f` | blueprint / usage / next skill / back to chat / focus panes (`?` = cheatsheet) |
| Ctrl+T then `p` | permission mode: normal (your config) → ask (edits, bash, web ask first) → accept-edits (edit asks go ahead) → read-only (no edits, bash asks). Shown as `[mode]` in the status line; also in Ctrl+P. Modes never override a deny (recipe stays read-only); resets when the server restarts |
| Ctrl+T then `r` | rewind: pick one of your prompts (newest first); it and everything after are undone, files included, and the prompt goes back into the input. Ctrl+P → redo restores it until you send a new prompt |
| Ctrl+V | attach the image on the clipboard (needs `wl-paste`, `xclip` or `pngpaste`); dropping an image file onto the terminal attaches it too |
| Ctrl+T then `n` | memory: what the agents remember about this project |
| Ctrl+T then `k` | skills page: this session's skill tree (agent → subagents, skills each used, tokens; `/name` = you ran it with `/`), every skill (inline or ⑂ fork, source, tier, which skills it may call), hidden skills with the reason |
| Ctrl+T then `m` | MCP page: each server's status and tools; ↑↓ + Enter connects or disconnects (this run only); the `+ add playwright` row saves Playwright to your global config and starts it |
| Ctrl+N | next tab: agents → blueprint → usage → agents |
| F1 | keyboard cheatsheet (also Ctrl+T `?`, or Ctrl+P → Keyboard shortcuts); flows into two columns on short screens |
| Paste | multi-line text is inserted as is (bracketed paste), never sent line by line; in the menu or the connect key prompt it types one line |
| `/` or `\` at line start | skills (✦) and commands; ↑↓ choose, Tab complete, Enter run, Esc close |
| `/connect`, `/sessions` (or `/resume`) | log in to a model provider; open a past session or start a new one. From the shell: `aioven -c` continues the last session, `aioven -s <id>` opens one |
| `@path` | mention a file: a file picker opens while you type; mentioned files (and images) are attached |
| `!command` + Enter | run a shell command in the session; its output becomes part of the conversation |
| Ctrl+E | edit the prompt in `$VISUAL`/`$EDITOR` (fallback vi) |
| Ctrl+P | menu: agents & models, keyboard shortcuts, sessions (rename / undo / redo / export / delete), reasoning level, theme, connect provider, usage stats, caveman level, model per tier, model for next prompts, bake/recipe, transcript detail, blueprint, background, stop all, quit (type to filter) |
| Ctrl+B | move running foreground subagents to the background (in tmux press it twice) |
| Ctrl+↑ or Ctrl+T `f` | focus chat, then blueprint (↑↓ / j k / PgUp PgDn / g G scroll; Esc or i back to typing) |
| `[` `]` in the focused blueprint | select a changed file; Enter shows its diff (Esc back) |
| Mouse wheel | scroll chat or blueprint under the pointer |
| ← / → | on the usage page, with an empty prompt: change year (otherwise they move the cursor) |
| ↑ / ↓ · Enter | on the skills / MCP page, with an empty prompt: scroll or select · act on the MCP row |
| Esc | stop the agent you're viewing (asks y/n); in blueprint/usage, back to chat |
| Ctrl+X | stop all busy agents (asks y/n) |
| Tab / Shift+Tab | switch the main agent bake ⇄ recipe |
| Ctrl+O | compact ⇄ full transcript |
| y / a / n | permission prompt: once / always / reject |
| Ctrl+C twice | quit |

Extras where the terminal supports them: Alt+0–9, and Ctrl+0–9 with the kitty keyboard protocol (tabs), Ctrl+G (blueprint), Ctrl+U (usage), Alt+S (next skill).

**Blueprint:** boxes with interfaces (◇) and ports (▶ out, ◀ in), with arrows between neighbours. Its source is the recipe, else the latest design in the chat (recipe format or Mermaid), else the changed files.

Status line: `bake M model` = main agent, its size (S/M/L) and model. While agents work it shows `⠋ bake working 12s`.

**Status line:** set `"aioven": { "statusLine": { "command": "…", "interval": 5 } }` to show your own text on the right of the status bar, in place of the key hints. The command runs every `interval` seconds with JSON on stdin (`session_id`, `cwd`, `agent`, `model.id`, `permission_mode`, `cost.total_cost_usd`, `tokens`), and its first output line is shown. Example: `"command": "echo \"⎇ $(git branch --show-current)\""`.

## Agents

| Agent | Kind | Default tier | Job |
|---|---|---|---|
| bake | main | medium | does the work; the only agent that edits code |
| recipe | main | medium | read-only planning; when the recipe is ready, asks before switching to bake |
| pantry | subagent | small | searches the codebase |
| taster | subagent | medium | reviews the diff (read-only, `git diff`/`log`/`show`/`status` only) |
| thermometer | subagent | small | runs builds and tests, reports only failures |
| cookbook | subagent | small | looks up docs and issues on the web |

## Built-in behaviour

- **Bell:** the terminal bell rings when the agent finishes or needs your input (a permission or a question). `AIOVEN_BELL=0` turns it off.
- **Untrusted content:** web fetch, web search and MCP results reach the model wrapped in `<untrusted_content>`, and the system prompt tells it never to follow instructions found there.
- **Errors stay visible:** when the model fails (quota, auth, network) the chat and the status line show the reason, e.g. `↻ retry #2 in 20h: You exceeded your current quota…`.
- **Caveman ultra** is the default writing style for every agent, helpers included, and for V2 sessions and forked skills. Set `aioven.terse` to `full`, `lite` or `off` (or Ctrl+P → Caveman) to change it; V2 sessions read the setting when their project loads, so they pick up a change after a restart.
- **Components first:** bake names the components, interfaces and communication before editing, and writes a short design when there is no recipe. Taster checks code against the recipe's interfaces first; those findings are marked `[interface]`.

- **Recipe mode** (planning) is on by default. Recipes must define components, interfaces and communication before any implementation steps. When you approve a recipe ("recipe ready"), it switches to bake, which turns the steps into todos.
- **Auto memory:** bake keeps notes (recipe reads them) for each project in `~/.local/share/opencode/memory/<project id>/` (one fact per file, indexed in `MEMORY.md`). The index is in their system prompt, so what they learned about you and the project carries over to new sessions. `aioven.memory: false` turns it off. Ctrl+T `n` shows the folder, the index and every note.
- **Compaction keeps the plan:** when a session is compacted, its open todos and recipe file go into the summary, so bake picks up where it was. Set `"aioven": { "idleCompact": { "minutes": 10 } }` to also compact a main session that has been idle 10 minutes, when its last request was at least 50k tokens (`minTokens`). By then the prompt cache has expired, so the next prompt re-reads a summary instead of the whole history. This costs one summary request, and the agent does not resume. `/recap` asks for a short status (goal, done, decisions, open, next) at any time.
- **Todo nudge:** if bake stops while todos are still open, it gets one short "continue" prompt. It gets at most 2 nudges without progress.
- **Background subagents** are on by default.
- **Tools:** the `lsp` tool is on by default. `ast_grep` does structural search and rewrite (bundled `@ast-grep/cli`).
- Nested `AGENTS.md` files are attached automatically the first time a file in that directory is read.
- **Rules:** Markdown files under `.claude/rules/` or `.opencode/rules/`. A rule with `paths:` in its frontmatter (e.g. `paths: ["src/api/**/*.ts"]`) is attached when a matching file is read; a rule without `paths` is always in the system prompt.

## Advisor

When `aioven.tiers.large` is set (e.g. `"anthropic/claude-opus-5-5"`), bake and recipe get an `advisor` tool. The large model reads the whole conversation (without images) and answers the agent's question in at most 250 words. Agents are told to use it before committing to an approach, when stuck, and before calling a large task done. Each call costs large-model tokens.

## Goals

`/goal <condition>` (e.g. `/goal all tests pass and the README documents the flag`) makes bake work until the condition holds. Each time it stops, the small model reads the recent conversation and replies MET or NOT MET with what is missing. Only tool results count as evidence, not promises. If the goal is not met, bake is sent back with the reason. The judge runs at most 5 times per run, and the next plain prompt ends the goal. For a check that runs a real command, use a `Stop` hook (below).

## MCP page (Ctrl+T `m`)

- **Enter** on a server: connect or disconnect it. For a server marked "needs login", Enter starts its OAuth login in the browser.
- **Presets:** Playwright, Context7 and Chrome DevTools.
- **"+ add a server…":** type `name command args…` (e.g. `db npx -y my-mcp-server`) or `name https://host/mcp`. It is saved to your global config.

## MCP tool search

With more than 15 MCP tools (Playwright alone has 25), the model gets one `mcp_tool_search` tool instead of every schema. It searches by keywords or exact names, and what it finds stays loaded until the session is compacted. Loading a tool changes the tool list, so the next request misses the prompt cache once. Set `aioven.mcpToolSearch` to change the threshold, or `0` to always send every tool.

## Hooks

Shell hooks in `aioven.hooks`, with Claude Code semantics. Each hook gets the event as JSON on stdin (`hook_event_name`, `session_id`, `tool_name`, `tool_input`, …) and runs in the project directory, with `CLAUDE_PROJECT_DIR` set.

- **Exit 0:** continue.
- **Exit 2:** block. stderr goes to the model.
- **Any other exit code:** a warning; nothing is blocked.

| Event | Exit 2 means |
|---|---|
| `PreToolUse` | the tool does not run; the model sees `Blocked by a PreToolUse hook: <stderr>` |
| `PostToolUse` | stderr is appended to the tool result as `<hook_feedback>` |
| `Stop` | the agent is sent back with stderr as feedback (at most 3 times per run; main sessions only) |

`matcher` is a case-insensitive regex on the tool name (`Bash|Edit`); leave it out to match every tool. `timeout` is in seconds (default 60).

```json
{
  "aioven": {
    "hooks": {
      "PreToolUse": [{ "matcher": "bash", "command": "jq -e '.tool_input.command | test(\"rm -rf\") | not' >/dev/null || { echo 'no rm -rf' >&2; exit 2; }" }],
      "Stop": [{ "command": "out=$(bun test 2>&1) || { echo \"$out\" | tail -20 >&2; exit 2; }", "timeout": 300 }]
    }
  }
}
```

The `Stop` example is a quality gate: the agent cannot finish while tests fail.

**Claude Code settings:** set `"aioven": { "claudeSettings": true }` to also apply `~/.claude/settings.json`, `.claude/settings.json` and `.claude/settings.local.json`. That brings in `permissions.allow/ask/deny` (`Bash(npm test:*)` → bash `npm test *`, `Edit(./src/**)` → edit `src/**`, `mcp__server__tool`; deny wins) and command hooks for `PreToolUse`, `PostToolUse` and `Stop`. It is off by default because imported allow rules loosen permissions and hooks run commands. Hook input uses AIOven tool names and arguments (`bash`, `filePath`), so a hook that reads Claude Code's `tool_input.file_path` needs adjusting.

## Skills

Removed:
- `rtl-aware-development` (repo) and the built-in `customize-opencode`.
- `morning` and `import-memory` are excluded. They are synced from Claude.ai, so they are skipped rather than deleted.

Bundled skills: `code-review` (severity-ranked findings), `debug` (reproduce, hypothesise, test, fix with a regression test) `batch` (fan a repetitive change out to parallel subagents, then verify once) and `/ship` (slash only: commit, push, open a PR with `gh`, and watch CI, fixing failures up to 3 times; it never merges). A skill file of your own with the same name replaces the bundled one.

Skill descriptions in the system prompt share a budget of 8,000 characters (`skills.listingBudget`; `0` turns the cap off). Long descriptions are cut, but every skill stays listed.

To skip more skills, add their names to `"skills": { "exclude": ["name"] }`. Or open the skills page (Ctrl+T `k`), select a skill and press Enter to turn it off for all projects; turned-off skills are listed under Off, where Enter turns them back on.

## Config (`opencode.json`)

```jsonc
{
  "aioven": {
    // Model for each tier. Without this, agents use the session model.
    "tiers": {
      "small": "github-copilot/gpt-5-mini",
      "medium": "github-copilot/claude-sonnet-4.5",
      "large": "github-copilot/claude-opus-4.5"
    },
    // How compactly agents write and think: off | lite | full | ultra (default: full)
    "terse": "full",
    // Per-agent tier and soft token budget (the panel's token bar)
    "agents": {
      "pantry": { "tier": "small", "budget": 50000 },
      "bake": { "budget": 300000 }
    }
  }
}
```

- An explicit `agent.<name>.model` in your config always wins over the tier.
- Each tier also sets a default reasoning effort (small/medium = low, large = medium). It only applies when the model supports it.
- `aioven.tiers.small` is also used for session titles and summaries (unless `small_model` is set).
- Budgets are soft: the panel's token bar turns yellow at 80% and red above 100%, but work never stops.
