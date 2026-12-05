# Skills-first AIOven — initial design (draft for discussion)

Status: agreed design, 2026-12-05. Decisions are in section 8. Phases 1–3 are built on branch `skills-first`; section 9 lists what was built and what was deferred.

Source for the Claude Code model: the public docs only, <https://code.claude.com/docs/en/skills> and <https://code.claude.com/docs/en/sub-agents>, plus real `SKILL.md` files on this machine (`~/.claude/skills/synced/*`, `~/.agents/skills/*`). Fields marked **[AIOven]** are our extensions. Every other field is spelled exactly as Claude Code spells it, so existing skills keep working unchanged.

## 1. The idea in one paragraph

Today AIOven has **six agents**, each a persona with its own prompt, tier, budget and tab: bake, recipe, pantry, taster, thermometer and cookbook. Capability lives in *who* does the work. Skills-first turns that around. There is **one loop** (the oven), and capability lives in *what it knows how to do*: skills. A skill is a folder holding a `SKILL.md` and optional scripts and references. Its description is always in context, its body loads only when it's used, and its frontmatter says how it runs. That covers which tools, which model tier, and whether it runs **inline** in the main conversation or **forked** into an isolated child session that returns a summary. Subagents don't disappear; they become an *execution mode of a skill* instead of first-class personas. Adding a capability means dropping in a folder, not writing an agent.

## 2. What exists today (file refs)

| Piece | Where | State |
|---|---|---|
| Skill discovery | `packages/opencode/src/skill/index.ts` | Scans `~/.claude/skills`, `~/.agents/skills`, project `.claude`/`.agents` up to the worktree, config dirs, `skills.paths`, `skills.urls`. Good. |
| Skill shape | `Skill.Info` (same file) | Only `name`, `description`, `location`, `content`. Every other frontmatter field is dropped. |
| Skill tool | `packages/opencode/src/tool/skill.ts` | Asks the `skill` permission, then returns the body plus a sampled file list (10). No args, no substitutions, no tool scoping, no fork. |
| Skill permission | `Permission.evaluate("skill", name, agent.permission)` in `Skill.available` | Per-agent allow/deny already works. Reuse it. |
| Exclusion | `AIOvenDefaults.EXCLUDED_SKILLS` (`packages/core/src/aioven.ts`) + `skills.exclude` | A hand-kept deny list. |
| Agents | `packages/opencode/src/agent/agent.ts` (prompts in `agent/prompt/*.txt`) | bake/recipe primary; pantry/taster/thermometer/cookbook subagents. |
| Subagent run | `packages/opencode/src/tool/task.ts` | Creates a child session (`parentID`) with `subagent_type`. |
| Commands | `packages/opencode/src/command/` | Separate from skills. The TUI already merges both into the `/` popup. |
| TUI-rs | `packages/tui-rs` | Agent tabs 0–9, the AGENTS panel, and a top bar that already lists *skills used in the session*. |

**Live evidence of the gap:** the `/` popup in a fresh session lists `artifact-emulator`, `built-in-browser`, `chrome-browser`, `computer-use` and `docs`. Those are Claude.ai-synced skills that need tools AIOven doesn't have. Their own frontmatter says so, e.g. `compatibility: "Cloud sessions only…"`. We currently have no way to act on that except growing `EXCLUDED_SKILLS`.

## 3. Components

```
 ┌──────────────┐   frontmatter    ┌──────────────┐  listing (names+desc)  ┌──────────────┐
 │ SkillSchema  │◀──── parse ──────│ SkillRegistry│───────────────────────▶│ System prompt│
 │ (core/schema)│                  │ (opencode)   │                        └──────────────┘
 └──────────────┘                  └──────┬───────┘
                                          │ resolve(name, args)
                             ┌────────────▼────────────┐
  user: /name args  ───────▶ │      SkillInvoker       │ ◀─────── model: skill({name, args})
                             │ substitute · preprocess │
                             └──────┬───────────┬──────┘
                          inline    │           │   fork
              ┌─────────────────────▼─┐       ┌─▼──────────────────────────────┐
              │ SkillScope (on the    │       │ child Session (V2), skill body │
              │ main loop): grants,   │       │ = task, tier model, tool set;  │
              │ disallowed tools,     │       │ returns a summary message      │
              │ until the turn ends   │       └────────────────────────────────┘
              └───────────────────────┘
                     events: skill.invoked / skill.finished (tokens, tier, mode) ──▶ TUI-rs SKILLS panel
```

### 3.1 SkillSchema — `packages/schema/src/skill.ts` (`Skill.Info` + `Skill.Meta`), parsed by `packages/core/src/skill/frontmatter.ts`
This is the Effect Schema for frontmatter. It sits in Core so Server, Protocol and the TUI read one definition, which respects the Schema → Core → Server direction rule.

| Field | Source | Meaning in AIOven |
|---|---|---|
| `name`, `description`, `when_to_use` | CC | Listing entry, capped at 1,536 chars like CC. |
| `argument-hint`, `arguments` | CC | Shown in the `/` popup; named positional args. |
| `disable-model-invocation` | CC | User-only (`/name`); not listed to the model. |
| `user-invocable` | CC | `false` hides the skill from `/`; model-only. |
| `allowed-tools` | CC | Tools pre-approved while the skill is active, incl. `Bash(git diff *)` rules. |
| `disallowed-tools` | CC | Tools removed while it is active. |
| `model`, `effort` | CC | Model or `inherit`; reasoning effort. |
| `context: fork`, `agent`, `background` | CC | Run in an isolated child session; `background` defaults to `true` as in CC. |
| `paths` | CC | Globs; the skill is listed only after a matching file is touched. This reuses the nested-`AGENTS.md` trigger AIOven already has. |
| `compatibility` | Agent Skills spec | Free text in CC. We **read** it (see 3.5). |
| `hooks`, `shell`, `license`, `metadata` | CC | Parsed; `hooks` deferred. |
| `tier: small\|medium\|large` | **[AIOven]** | Resolves through `aioven.tiers`. Wins over `model` only when `model` is absent. |
| `budget` | **[AIOven]** | Soft token budget for one invocation (the panel bar). |
| `requires-tools` | **[AIOven]** | Hard tool requirement; the skill is hidden when a tool is missing (3.5). |

Unknown keys are ignored, as in CC. That keeps every skill on disk loading.

### 3.2 SkillRegistry — extend `skill/index.ts`
- `Skill.Info` gains `meta: SkillSchema.Type` and `source: "bundled" | "personal" | "project" | "synced" | "plugin" | "url"`.
- Commands merge into the registry: `.opencode/command/*.md` becomes a skill with `disable-model-invocation` defaulted by type. On a name clash the skill wins, as in CC.
- **Listing budget:** names are always listed. Descriptions fill a budget of about 1% of the model's context window (the CC rule), and the least-invoked descriptions drop first. Invocation counts come from the usage store we already keep.

### 3.3 SkillInvoker — replaces the body of `tool/skill.ts`
1. `require(name)`, then the `skill` permission (unchanged).
2. **Substitute** `$ARGUMENTS`, `$N`, `$ARGUMENTS[N]`, `$name` and `${CLAUDE_SKILL_DIR}`/`${CLAUDE_PROJECT_DIR}`/`${CLAUDE_SESSION_ID}`. We use CC's variable names verbatim so copied skills work. If no placeholder takes the args, append `ARGUMENTS: …`.
3. **Preprocess** `` !`cmd` `` and ` ```! ` blocks through the permission engine. A command not covered by `allowed-tools` or an existing allow rule **aborts** the invocation; nothing runs silently. A setting can disable this.
4. Dispatch by mode (3.4). The tool parameter becomes `{ name, args? }`.

### 3.4 Execution modes
- **Inline (default when `context` is absent).** The body is injected as one message and stays in history. A `SkillScope` is pushed for the rest of the turn. While it is active, `allowed-tools` adds `allow` rules and `disallowed-tools` hides tools, both layered on the main agent's ruleset, and it pops at the turn boundary. Compaction re-attaches the last invocation of each active skill, truncated (CC: 5k tokens each, 25k total).
- **Fork (`context: fork`).** A **child V2 Session** (`parentID`) runs the skill body as its task. Its system prompt comes from `agent` (default: a minimal "worker" prompt). Its model is resolved by skill `model`, then `tier`, then the parent's model, and its tool set is the parent's ∩ `allowed-tools` − `disallowed-tools`. It sees **no parent history**. It returns its final message as the skill result. Per AGENTS.md: it uses `SessionV2.prompt` + `SessionExecution.wake`, never the legacy `SessionPrompt.loop`, and makes one `llm.stream` per provider turn. Forks run in the **foreground** for now: V2 has no background-job wiring yet, so `background` is parsed but not acted on.

The rule of thumb is from the CC docs: fork only skills that are a **task** ("review the diff and report"), never ones that are **guidelines** (style, conventions). A forked guideline returns nothing useful.

### 3.5 Compatibility filter (fixes the popup noise)
A skill is hidden from both the listing and `/` when any of these hold:
- its `requires-tools` names a tool the current session doesn't have;
- its `compatibility` matches a known host phrase we can't satisfy (`Cloud sessions only`, `Cowork`, `claude.ai`). This is a small table in `AIOvenDefaults`, not per-skill;
- it is in `skills.exclude`.

Hidden skills stay visible in Ctrl+P → Skills… with the reason ("needs: chrome tools"), so the user can force one on (`skills.force: [name]`). `EXCLUDED_SKILLS` shrinks to the cases the filter can't see.

## 4. Today's agents → bundled skills

Bundled skills ship in `packages/core/src/aioven/skills/<name>/SKILL.md` (copied in at build time) and are overridable by a personal or project skill of the same name.

| Today | Becomes | Mode | Tier | Tools | Budget |
|---|---|---|---|---|---|
| bake | **the oven**: the only loop, the only writer | — | medium | all | 300k |
| recipe | `recipe`: write components → interfaces → communication → steps | inline + read-only scope (`disallowed-tools: edit write apply_patch`) — *or keep as mode, Q1* | medium | read, grep, glob, lsp, ast_grep, plan_exit | — |
| pantry | `explore` | fork | small | read, grep, glob, lsp, ast_grep | 50k |
| taster | `review`: diff against the recipe interfaces, `[interface]` findings first | fork | medium | read, grep, `Bash(git diff *)`, `Bash(git log *)`, `Bash(git show *)`, `Bash(git status*)` | 100k |
| thermometer | `test`: run builds/tests, report failures only | fork | small | read, shell | 50k |
| cookbook | `docs-lookup` | fork | small | webfetch, websearch, read | 50k |
| todo nudge, components-first, caveman | stay as **system behaviour** (prompt + hooks) | — | — | — | — |

The prompts in `agent/prompt/*.txt` move into those skill bodies almost verbatim; the content already reads as task instructions. The `task` tool stays for ad-hoc delegation but stops being how built-in capability is reached.

**Config migration:** `aioven.agents.<name>.{tier,budget}` becomes `aioven.skills.<name>.{tier,budget}`. The old keys are read once and mapped with a deprecation notice. An explicit `agent.<name>.model` maps to the skill's `model`.

## 5. TUI-rs

- **Right bar AGENTS → SKILLS:** active inline skills (●), running forks (spinner, tier letter, model, tokens against budget), and the last few finished ones. The S/M/L colouring stays (green = recommended, yellow = changed). Ctrl+P → "Skills & models…" replaces "Agents & models…".
- **Tabs:** `0` = oven; `1`–`9` = **forked skill runs** in this session (titled by skill name, e.g. `2 review`). The tab plumbing is unchanged because forks are still child sessions. The existing "skills used" strip in the top bar becomes the source of truth.
- **`/` popup:** shows `argument-hint`, marks forked skills (⑂) and model-only/user-only ones, and hides incompatible ones (3.5).
- **Chat:** an invocation renders as one line, `✦ review (fork · S · 12k)`, expandable with Ctrl+O like tool calls.
- **Events:** `skill.invoked {name, mode, tier, sessionID}` and `skill.finished {tokens}`, published on the existing event bus, so the TUI never infers skill state from tool parts.

## 6. Communication

- Model → `skill({name, args})` → SkillInvoker → inline message + scope **or** child Session → summary returns as the tool result.
- User → `/name args` → the same SkillInvoker (no separate command path).
- SkillInvoker → Permission (grants, preprocessing checks) → Session (inject / spawn) → EventV2 (`skill.*`) → TUI-rs.

## 7. Phasing (each phase ships on its own)

1. **Schema + registry + filter:** parse full frontmatter, add compatibility hiding, merge commands. The popup noise is gone and nothing else changes.
2. **Invoker inline:** args, substitutions, `allowed-tools`/`disallowed-tools` scope, `!` preprocessing behind a permission check.
3. **Fork mode** on V2 child sessions, tier/model resolution, `skill.*` events.
4. **Bundled skills** replace pantry, taster, thermometer and cookbook, plus config migration.
5. **TUI-rs SKILLS panel**, fork tabs and popup marks.
6. recipe/bake decision applied (Q1).

## 8. Decisions (agreed 2026-12-05)

1. **bake ⇄ recipe stays a mode.** Tab flips the one loop between plan (read-only scope + plan prompt) and build (all tools). `/recipe` remains as a skill alias that enters plan mode. Phase 6 means applying this, not a new skill.
2. **Inline by default; fork is opt-in** with `context: fork`. The built-in task skills (explore, review, test, docs-lookup) set it explicitly.
3. **Commands merge fully into skills.** There is one registry and one `/` path. A command file becomes a user-only skill (`disable-model-invocation: true`), and on a name clash the skill wins.
4. **Skill → skill:** an inline skill may invoke any skill. A forked skill may invoke only the skills listed in its own `skills:` field.
5. **Built-in skills live in the repo** under `packages/core/src/aioven/skills/<name>/SKILL.md`. A personal or project skill with the same name overrides them.
6. **Synced Claude.ai skills are filtered by compatibility** (3.5). We keep scanning them, hide the ones whose host or tools we can't provide, and show hidden ones in Ctrl+P with the reason.
7. **Budgets are per invocation.** Each skill run gets a bar against its skill's `budget`, plus the session total.

First build: **phases 1–3 together** (schema + registry + filter, inline invoker, fork mode on V2 child sessions).

**Runtime (agreed 2026-12-05):** forked skills run on the **V2 session core only**. The TUI still talks to the legacy loop (`/session/{id}/prompt_async`), so forks work on V2 but not yet in the TUI. That is accepted until the app moves to V2.

## 9. Built (phases 1–3) and deferred

| Phase | Where | Runtime |
|---|---|---|
| 1. Frontmatter + compatibility filter | `schema/src/skill.ts`, `core/src/skill/frontmatter.ts`; legacy `opencode/src/skill/index.ts`, `command/index.ts` | **both**. This is the part visible in today's TUI: host-only skills are gone from `/` and from the model's list, and a skill now wins a name clash with a command. |
| 2. Inline invoker | `core/src/skill/invocation.ts` (pure), `skill/invoker.ts`, `skill/scope.ts`; `tool/skill.ts` (`args`), `SessionV2.skill` | V2 |
| 3. Fork | `core/src/skill/fork.ts`: a late-bound global registry the invoker depends on. `skill/fork-local.ts` registers the runtime into it and is added to both servers' graphs next to `SessionExecutionLocal`. `SessionV2.create({ parentID })` | V2 |

Behaviour as built:
- **Arguments (V2 only).** Skills use CC semantics: `$0` is the first argument, plus `$ARGUMENTS[N]`, named args, `${CLAUDE_SKILL_DIR}`/`${CLAUDE_PROJECT_DIR}`/`${CLAUDE_SESSION_ID}` and `\$`. In today's TUI (legacy), `/skill args` still goes through `SessionPrompt.command`, which uses OpenCode's 1-based `$1` (`$0` there misbehaves). Merged command files keep `$1` everywhere.
- **`!` commands** never prompt. Each one must already be allowed by the agent's rules or the skill's `allowed-tools`; otherwise the invocation aborts with "add Bash(cmd) to allowed-tools". A non-zero exit aborts too (append `|| true`), and the timeout is 2 minutes.
- **Inline grants** live in `SkillScope`, in memory per Session, and are **never stronger than the agent**:
  - `allowed-tools` becomes an *allow* grant that only lifts an agent "ask". An agent deny (e.g. plan mode's read-only rules) always wins, so `allowed-tools: Write` cannot re-enable editing.
  - `disallowed-tools` (and a fork's `skills:` list) becomes a *restriction* that is evaluated separately and can only deny.
  - Tool materialization applies restrictions only, so allows never re-show a tool the agent disabled.
  - Grants clear when `SessionRunner.run` exits (success, failure or interrupt). There is one known race: a wake that lands exactly as a drain ends starts the next drain without the grant. It fails safe, because the user gets asked.
- **Retries.** `SessionV2.skill` with an already admitted message id is a no-op, so `!` commands and forks never rerun.
- **Forks** run in a child Session with `parentID` and no parent history, and get the skill's rules. Only the skills listed in `skills:` may be loaded (decision 4). Depth is capped at 2: the oven → a fork → a skill that fork lists. Interrupting the caller interrupts the child. A crash fails the call and is never retried. The answer returns as `<skill_result>`.

Deferred:
- **Tier → model in V2.** V2 `Config.Info` has no `aioven` section, so a fork uses the skill's `model:`, else the parent's model. `tier`/`budget` are parsed but not yet applied.
- **Background forks** (`background: true`): no V2 background-job wiring yet.
- **Ctrl+P "hidden skills" view and the TUI SKILLS panel** (phase 5). The legacy `/skill` response already carries `incompatible` reasons.
- **Bundled skills** replacing pantry, taster, thermometer and cookbook (phase 4), and the listing budget.
- **Existing gap, not from this work:** legacy `SessionPrompt.command` runs `` !`cmd` `` in command and skill templates with no permission check. Skills reach that path through the `/` menu.
