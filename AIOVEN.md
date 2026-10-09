# AIOven

AIOven is a fork of OpenCode that works more like Claude Code: one main agent writes the code, small read-only subagents help it, and a right-hand panel shows what every agent is doing and how many tokens it has used.

Install from this checkout with `bin/aioven-install` (needs bun and Rust). It installs the dependencies, builds the terminal client and links `~/.local/bin/aioven`. Then run `aioven [project-path]`. The launcher rebuilds the terminal client by itself when its sources change.

A new session is created only when you send the first prompt, so starting and quitting leaves nothing behind.

## Screen (Ratatui client, default)

`aioven` starts the Ratatui client (`packages/tui-rs`); the old OpenTUI interface was removed. `aioven run "…"` (one-shot, scripts) and `aioven --mini` still use run mode.

Options: `aioven [dir] [-s <id> | -c] [--model provider/model] [--agent bake|recipe] [--prompt text]`, `aioven attach <url>`.

- **Top bar:** one tab per agent (`0` = main, `1`–`9` = subagents) with live status, then the skills used in the session, then `U usage` and `G blueprint` (Ctrl+G).
- **Middle:** the blueprint on top (recipe components, their interfaces, changed files, communication), chat of the selected tab below. Tool calls show as one line each.
- **Sidebar:** tokens burned per agent against its budget, total and cache hit, running tasks, recipe progress and ETA.
- **Bottom:** the input box (shows the current main agent) and a status line.

**Right bar:** AGENTS lists the 6 agents with their size (S/M/L) and model, always visible. The dot is lit while an agent runs. The size letter is green when it's the recommended size and yellow when you changed it. A dimmed model means the agent uses your default model (subagents use their parent's). Below it are TOKENS BURNED and RUNNING.

## Keys

| Key | Action |
|---|---|
| Enter | new line |
| Shift+Enter | send (Enter, Alt+Enter and Ctrl+Enter add a new line) |
| Ctrl+0–9 (or Alt+0–9) | open tab N; never types into the input |
| `/` or `\` at line start | skills (✦) and commands; ↑↓ choose, Tab complete, Enter run, Esc close |
| `/connect` | log in to a model provider (API key or browser login) |
| `/sessions` | open a past session or start a new one (also in Ctrl+P) |
| `@path` | mention a file: a file picker opens while you type; mentioned files (and images) are attached to the prompt |
| `!command` + send | run a shell command in the session; its output becomes part of the conversation |
| Ctrl+E | edit the prompt in `$VISUAL`/`$EDITOR` (fallback vi) |
| Ctrl+U | usage page: heat map of tokens per day for a year (←/→), monthly bars, totals since install |
| Ctrl+P | menu: agents & models (pick a model or size per agent, ★ = recommended size), sessions, session rename / undo last turn / redo / export / delete, reasoning level, theme, connect provider, usage stats, caveman level, model per tier, model for next prompts, bake/recipe, transcript detail, blueprint, background, stop all, quit (type to filter) |
| Ctrl+B | move running foreground subagents to the background (inside tmux press Ctrl+B twice, or use the Ctrl+P menu) |
| Ctrl+↑ | focus chat, then blueprint (↑↓ / j k / PgUp PgDn / g G scroll; Esc or i back to typing) |
| `[` `]` in the focused blueprint | select a changed file; Enter shows its diff (Esc back) |
| Mouse wheel | scroll chat or blueprint under the pointer |
| Ctrl+G (or Alt+B) | full-height blueprint: boxes with interfaces (◇) and ports (▶ out, ◀ in), arrows between neighbours. Its source is the recipe, else the latest design in the chat (recipe format or Mermaid), else the changed files. Esc returns. |
| Alt+S | next skill tab |
| Esc | stop the agent you're viewing (asks y/n); on an idle subagent tab, back to main |
| Ctrl+X | stop all busy agents (asks y/n) |
| Tab | switch the main agent bake ⇄ recipe |
| Ctrl+O | compact ⇄ full transcript |
| y / a / n | permission prompt: once / always / reject |
| Ctrl+C twice | quit |

Status line: `bake M model` = main agent, its tier (S/M/L = small/medium/large) and model. `G blueprint` = the blueprint tab and its key (Ctrl+G).

Shift+digits are not tab keys, because Shift+1 is how you type `!`.

Under tmux, Shift+Enter needs extended keys:

```
set -s extended-keys on
set -as terminal-features '*:extkeys'
```

Inside tmux, Shift+Enter needs `set -s extended-keys on` in `~/.tmux.conf`.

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

- **Errors stay visible:** when the model fails (quota, auth, network) the chat and the status line show the reason, e.g. `↻ retry #2 in 20h: You exceeded your current quota…`.
- **Caveman ultra** is the default writing style for every agent, helpers included. Set `aioven.terse` to `full`, `lite` or `off` to change it.
- **Components first:** bake names the components, interfaces and communication before editing, and writes a short design when there is no recipe. Taster checks code against the recipe's interfaces first; those findings are marked `[interface]`.

- **Recipe mode** (planning) is on by default. Recipes must define components, interfaces and communication before any implementation steps. When you approve a recipe ("recipe ready"), it switches to bake, which turns the steps into todos.
- **Todo nudge:** if bake stops while todos are still open, it gets one short "continue" prompt. It gets at most 2 nudges without progress.
- **Background subagents** are on by default.
- **Tools:** the `lsp` tool is on by default. `ast_grep` does structural search and rewrite (bundled `@ast-grep/cli`).
- Nested `AGENTS.md` files are attached automatically the first time a file in that directory is read.

## Skills

Removed:
- `rtl-aware-development` (repo) and the built-in `customize-opencode`.
- `morning` and `import-memory` are excluded. They are synced from Claude.ai, so they are skipped rather than deleted.

To skip more skills, add their names to `"skills": { "exclude": ["name"] }`.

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
