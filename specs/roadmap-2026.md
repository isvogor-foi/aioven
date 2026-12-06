# AIOven vs the state of the art (December 2026)

Compared against Claude Code's **public** documentation (docs map dated 2026-12-05) and public write-ups on agentic coding harnesses. No leaked or proprietary material was used.

## What the best designs share

1. **Skills are the unit of capability; agents are just isolation.** Claude Code loads skill descriptions up front and full bodies on use. Skills run inline or forked (`context: fork`), and subagents mostly exist to keep context clean. AIOven's skills-first branch already follows this.
2. **Prompts suggest; the harness enforces.** Hooks, permission modes, sandboxing and policy files enforce behaviour. CLAUDE.md and skill text only ask for it.
3. **Context is a budget.** The best harnesses use deferred tool schemas (MCP tool search), path-scoped rules, auto memory, compaction, and trimming of tool output.
4. **Verification is built into the loop.** They wire tests, type errors (LSP), code review and "keep going until X" goals (`/goal`) into the agent's work.
5. **Parallel work uses isolation.** Worktrees per agent, background agents, an agent view, workflows that fan out to many subagents, and cross-session messaging.
6. **Multiple models.** A cheap model by default, plus an advisor or bigger model consulted at decision points, and effort levels.
7. **Everything is observable.** Usage and cost, cache hits, status line, OpenTelemetry.
8. **Everything is packaged.** Plugins bundle skills, hooks, agents and MCP; headless mode, the SDK and CI run the same harness.

**AIOven's differentiators to keep:**
- A cheapest-correct posture: model tiers, per-agent budgets, and caveman by default.
- The blueprint view of components and interfaces.
- The usage heat map.
- The Rust TUI.

AIOven's natural pitch: *the agent that spends the fewest tokens to get verified, correct changes.*

## Todo

Priority: **P0** now, **P1** next, **P2** later. Size: **S** under a day, **M** days, **L** a week or more. A **check** item needs a quick look at the code before you scope it.

### P0: finish skills-first (the identity)
- [ ] **L** Run the TUI on the V2 runtime. **Blocked by V2 parity:** V2 has no task tool (subagents), no MCP tools, no LSP and no recipe/plan tools, so moving now would drop features. Those four are the real P0 for V2. Meanwhile, skills-first behaviour is brought to legacy where possible (items below). Forks stay V2-only (decision 9).
- [x] **S** Close the legacy gap for skills: slash-run skills run `` !`cmd` `` only when the agent or `allowed-tools` already allow it (a deny wins); anything else fails with a reason. Command files keep upstream OpenCode behaviour (this repo's own `commit.md` relies on it).
- [x] **S** One argument convention: `$0` for skills on legacy, as V2 already does. Command files keep `$1`.
- [x] **M** `allowed-tools` / `disallowed-tools` on legacy (slash menu and skill tool): allows only lift an ask, restrictions deny and hide the tool, nothing overrides an agent deny; cleared when the session goes idle.
- [x] **M** Bundled skills (legacy: `opencode/src/aioven/skills.ts`, location `<built-in>`, a same-named file on disk wins):
  - [ ] _Deferred: V2 forks._ pantry, taster, thermometer and cookbook as skills (they remain agents meanwhile);
  - [x] a `code-review` skill with severity-ranked findings;
  - [x] a `debug` skill (reproduce → hypothesise → test → fix with a regression test);
  - [x] a `batch` skill (fan-out to parallel subagents, then one verification).
- [ ] **M** _Deferred: V2 parity first._ V2 applies `tier` → model and `budget` per invocation. This needs the `aioven` config in V2, which now exists.
- [x] **M** Skill listing budget: `skills.listingBudget` (default 8,000 characters, split evenly, never under 120 per skill; deterministic, so cache-safe). Per-skill on/off is the skills-page toggle.
- [x] **S** Store slash-skill uses durably (`metadata.skill` on the prompt's text part), so the session skill tree survives a reload.

### P0: safety and trust
- [ ] **L** _Deferred: needs per-OS kernel features (bubblewrap/Landlock/Seatbelt) and testing on each platform._ An OS sandbox for bash: bubblewrap or Landlock on Linux, Seatbelt on macOS. Allowlists for filesystem and network, and an excluded-commands list.
- [x] **M** Permission modes as one TUI switch (Ctrl+T `p`, Ctrl+P): normal, ask, accept-edits, read-only. Modes only tighten (accept-edits only lifts edit asks) and never override a deny. Not done: an `auto` mode with a classifier (needs a cheap judge model per call), and persisting the mode across restarts.
- [x] **M** User hooks in config (`aioven.hooks`), with no JS plugin needed: `PreToolUse`, `PostToolUse` and `Stop`, Claude Code exit-code semantics. Not done: `SessionStart`, `PreCompact`, HTTP hooks.
- [x] **M** A rewind picker (Ctrl+T `r`, Ctrl+P): undo any prompt and everything after, files and conversation together. Not done: rewinding code only or conversation only (the legacy revert API does both).
- [x] **S** Web fetch, web search and MCP output carry `metadata.untrusted` and are wrapped in `<untrusted_content source=…>` when sent to the model, after truncation (forged closing tags neutralised; the TUI shows the raw output), and every agent's system prompt says to treat it as data.

### P1: context engineering
- [x] **M** MCP tool search: above `aioven.mcpToolSearch` MCP tools (default 15), the model gets `mcp_tool_search`, and matches load on demand until compaction (recorded in the call's metadata, so it survives reloads). Each load changes the tool list and misses the prompt cache once (see cache hygiene).
- [x] **M** Path-scoped rules: Markdown under `.claude/rules` or `.opencode/rules` with `paths:` globs is attached when a matching file is read (once per message, like nested AGENTS.md); rules without `paths` are always in the system prompt.
- [x] **M** Auto memory: agent-written notes with an index, plus a memory page in the TUI.
  - [x] notes: per-project folder `<data>/memory/<projectID>/` with a `MEMORY.md` index (first 200 lines in main agents' system prompt), written with the normal tools; `aioven.memory: false` turns it off;
  - [x] a memory page in the TUI (Ctrl+T `n`, Ctrl+P → Memory): folder, index and notes, read-only (verified live).
- [x] **S** Trim large tool output: already there (legacy `tool/truncate.ts` and V2 `ToolOutputStore` cap output at 2,000 lines / 50 KB and save the full text to a file the agent can read).
- [x] **M** Compaction:
  - [x] keep the recipe and open todos across a compaction (the summary prompt is told to keep them verbatim and to name the recipe file). The blueprint is derived from the recipe, so it follows;
  - [x] idle compaction, opt-in: `aioven.idleCompact: { minutes, minTokens? }` summarises a main session that stayed idle (cache cold) with a large last request; like /compact, no auto-continue;
  - [x] a `/recap` command (goal, done, decisions, open, next; no tools).
- [x] **S** Cache hygiene: changing the model, an agent's model or the caveman level mid-session says how many tokens the next request re-reads uncached. The system prefix stays stable (guarded by `test/aioven/cache-safety.test.ts`). Known one-off misses: an MCP tool-search load (tool list changes) and `allowed-tools` grants.

### P1: verification loop
- [x] **M** A quality gate: a `Stop` hook (e.g. `bun test`) sends the agent back with the failures, at most 3 times per run. Documented in AIOVEN.md.
- [x] **S** Feed LSP diagnostics back after each edit: already there (edit/write append LSP diagnostics to the tool result). AIOven also turns the `lsp` tool on by default.
- [x] **M** `/goal <condition>`: when the agent stops, the small model judges the condition from the recent conversation; if it is not met, the agent is sent back with what is missing (at most 5 checks per run; a judge error counts as met). Not done: a token or cost budget cap.
- [x] **M** A ship flow: bundled `/ship` skill (slash only): checks, branch, conventional commit, push, `gh pr create`, `gh pr checks --watch` with up to 3 fix rounds, review comments. Never merges or force-pushes.

### P1: parallel and long-running work
- [ ] **L** _Deferred: forks are V2-only (decision 9), blocked by V2 parity._ `isolation: worktree` for forks and subagents that edit, with a merge-back view in the blueprint.
- [ ] **M** _Deferred: V2-only forks._ Background forks (`background: true`) with a notification, and an agent view of every running session.
- [x] **M** An `advisor` tool for bake and recipe: the large tier (`aioven.tiers.large`) reads the whole conversation and answers a question. Only offered when a large tier is configured.
- [ ] **L** _Deferred: builds on V2 forks._ Workflows: a script fans out many forks and returns one result.
- [x] **M** `/loop 5m <prompt>` in the terminal: runs now, then every interval while the session is idle and nothing waits on you (minimum 10 s; slash commands work); `/loop stop`. Shown as `⟳ every 5m`. Not done: schedules that outlive the terminal (cron).

### P2: TUI
- [x] **S** The permission dialog previews edit diffs (16 lines, coloured). Not done: "always for this skill" (grants already lift asks for a skill's `allowed-tools`).
- [ ] **M** MCP page:
  - [x] OAuth login from the page: Enter on a `needs_auth` server starts the login (the server opens the browser);
  - [x] a form to add any server ("+ add a server…": `name command args…` or `name https://url`);
  - [ ] project vs global scope: the server's project-config PATCH writes `<dir>/config.json`, which project loading never reads (it reads `opencode.json(c)`), so the form saves to the global config only until that is fixed;
  - [x] more presets: Context7 and Chrome DevTools (no key needed). GitHub and Postgres need credentials, so they wait for the add-server form;
  - [x] a persistent enable toggle: Enter saves `mcp.<name>.enabled` for servers in the global config (verified live); project servers change for the run only.
- [x] **S** A per-skill enable toggle on the skills page (Enter; writes the global `skills.exclude`, Off section turns them back on).
- [x] **S** Dollars for the session (main agent plus its subagents) on the TOKENS BURNED Σ line, when the provider prices the model. Not done: per skill and per tier.
- [x] **S** Terminal bell when the agent finishes or needs input (`AIOVEN_BELL=0` turns it off). Not done: OS desktop notifications.
- [x] **S** A configurable status line: `aioven.statusLine.command` runs every `interval` s (default 5, 2 s timeout) with session JSON on stdin (`session_id`, `cwd`, `agent`, `model.id`, `permission_mode`, `cost.total_cost_usd`, `tokens`); its first line replaces the key hints.
- [x] **S** Images: Ctrl+V attaches the clipboard image (wl-paste, xclip or pngpaste); a dropped file's path becomes an `@path` mention. `@folder` already attaches a directory listing (the server detects directories), and `@https://…` stays in the prompt for webfetch. Not done: paths with spaces.

### P2: ecosystem
- [ ] **L** _Deferred: needs a package format and install/trust design._ Plugins: bundle skills, hooks, agents and MCP, install them from git, with namespacing.
- [x] **M** Headless mode: `aioven -p "…"` (= `aioven run`), `--schema` for JSON-schema output on stdout (exit 1 if the model produces none), and `--format json` for streamed JSON events (already upstream). Verified live against a mock provider.
- [ ] **M** _Deferred: needs this repo published and a GitHub runner to verify (upstream's `github/action.yml` installs upstream OpenCode)._ A GitHub Action built on headless mode. Meanwhile AIOVEN.md shows a workflow step using `aioven -p --schema`.
- [x] **S** Import Claude Code `settings.json` permissions and hooks, opt-in with `aioven.claudeSettings: true` (user, project and local files; deny wins). Not mapped: `WebFetch(domain:…)` (webfetch has no patterns), non-command hooks, other events.
- [x] **S** Editor integration through ACP: already there (`opencode acp`).

### P2: engineering health
- [x] **S** Flaky tests: the processor tests waited only 500 ms for the first streamed part and then hung until cleanup under load; the deadline is now 10 s (it returns as soon as the part arrives). `bun run test` already uses a 30 s timeout (the 5 s ones came from running `bun test` directly). `httpapi-listen` passed 3 runs in a row.
- [ ] **M** _Deferred: running them spends provider tokens; needs your go-ahead and a budget._ Evals:
  - skill-trigger accuracy;
  - a small task suite on your own repos;
  - tokens per verified task as the headline metric.
- [x] **S** OpenTelemetry: already built in. Set `OTEL_EXPORTER_OTLP_ENDPOINT` (plus optional `OTEL_EXPORTER_OTLP_HEADERS`, `OTEL_RESOURCE_ATTRIBUTES`) to export traces and logs over OTLP/HTTP JSON. Verified live with a mock collector; documented in AIOVEN.md. Not done: metrics.
- [ ] **L** Retire the legacy runtime once V2 reaches parity.

## Suggested order
1. TUI on V2, together with the `!cmd` fix.
2. Permission modes and hooks.
3. Rewind.
4. MCP tool search.
5. Taster gate and `/goal`.
6. Worktree forks and background forks.
7. Advisor tier.

Steps 1–5 make AIOven safe and cheap; steps 6–7 make it scale.

## Sources
- [Claude Code features overview](https://code.claude.com/docs/en/features-overview)
- [Claude Code docs map](https://code.claude.com/docs/en/claude_code_docs_map)
- [Anthropic: effective context engineering for AI agents](https://www.anthropic.com/research/effective-context-engineering-for-ai-agents)
- [Martin Fowler: context engineering for coding agents](https://martinfowler.com/articles/exploring-gen-ai/context-engineering-coding-agents.html)
- [Harness engineering for agentic AI coding tools (arXiv 2602.14690)](https://arxiv.org/pdf/2602.14690)
- [Agentic coding tools compared, 2026 (Requesty)](https://www.requesty.ai/blog/agentic-coding-tools-compared-2026-claude-code-cursor-codex-aider). Vendor comparisons disagree on benchmarks, so none are quoted here.
