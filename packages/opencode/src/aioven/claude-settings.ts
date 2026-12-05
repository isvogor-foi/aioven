export * as ClaudeSettings from "./claude-settings"

import path from "path"
import os from "os"
import { Schema } from "effect"
import type { ConfigAIOven } from "@opencode-ai/core/config/aioven"
import type { ConfigPermissionV1 } from "@opencode-ai/core/v1/config/permission"

/**
 * Claude Code settings.json → AIOven config: permission rules and hooks.
 * Read user, project and local files in Claude Code's precedence order (later wins).
 */
export async function load(worktree: string, home = os.homedir()) {
  const files = [
    path.join(home, ".claude", "settings.json"),
    path.join(worktree, ".claude", "settings.json"),
    path.join(worktree, ".claude", "settings.local.json"),
  ]
  const settings = await Promise.all(
    files.map(async (file) =>
      Schema.decodeUnknownOption(Settings)(
        await Bun.file(file)
          .json()
          .catch(() => undefined),
      ).pipe((o) => (o._tag === "Some" ? o.value : undefined)),
    ),
  )
  const found = settings.filter((s) => s !== undefined)
  return {
    permission: permission(found.flatMap((s) => rules(s.permissions))),
    hooks: hooks(found.map((s) => s.hooks ?? {})),
  }
}

const HookEntry = Schema.Struct({
  matcher: Schema.optional(Schema.String),
  hooks: Schema.Array(
    Schema.Struct({
      type: Schema.String,
      command: Schema.optional(Schema.String),
      timeout: Schema.optional(Schema.Number),
    }),
  ),
})
const Settings = Schema.Struct({
  permissions: Schema.optional(
    Schema.Struct({
      allow: Schema.optional(Schema.Array(Schema.String)),
      ask: Schema.optional(Schema.Array(Schema.String)),
      deny: Schema.optional(Schema.Array(Schema.String)),
    }),
  ),
  hooks: Schema.optional(Schema.Record(Schema.String, Schema.Array(HookEntry))),
})
type Settings = Schema.Schema.Type<typeof Settings>

type Rule = { permission: string; pattern: string; action: ConfigPermissionV1.Action }

/** allow, then ask, then deny per file, so deny wins under last-match-wins. */
function rules(permissions: Settings["permissions"]): Rule[] {
  const actions = ["allow", "ask", "deny"] as const
  return actions.flatMap((action) => (permissions?.[action] ?? []).flatMap((entry) => rule(entry, action)))
}

const TOOLS: Record<string, string> = {
  Bash: "bash",
  Read: "read",
  Edit: "edit",
  Write: "edit",
  MultiEdit: "edit",
  NotebookEdit: "edit",
  Glob: "glob",
  Grep: "grep",
  LS: "list",
  WebFetch: "webfetch",
  WebSearch: "websearch",
  Task: "task",
}

/** `Bash(npm test:*)` → bash `npm test *`; `Edit(./src/**)` → edit `src/**`; `mcp__github__search` → `github_search`. */
export function rule(entry: string, action: ConfigPermissionV1.Action): Rule[] {
  const match = entry.match(/^([\w-]+)(?:\((.*)\))?$/)
  if (!match) return []
  const [, tool, specifier] = match
  if (tool.startsWith("mcp__")) {
    const [server, name] = tool.slice(5).split("__")
    return [{ permission: name ? `${server}_${name}` : `${server}_*`, pattern: "*", action }]
  }
  const permission = TOOLS[tool]
  if (!permission) return []
  if (!specifier || specifier === "*") return [{ permission, pattern: "*", action }]
  // webfetch and websearch take one action, not patterns; skip `WebFetch(domain:…)`
  if (permission === "webfetch" || permission === "websearch") return []
  if (permission === "bash") return [{ permission, pattern: specifier.replace(/:\*$/, " *"), action }]
  return [{ permission, pattern: specifier.replace(/^\.\//, "").replace(/^\/\//, "/"), action }]
}

function permission(list: Rule[]) {
  const result: Record<string, Record<string, ConfigPermissionV1.Action>> = {}
  for (const item of list) {
    const patterns = (result[item.permission] ??= {})
    // re-insert so the latest rule is last (last match wins)
    delete patterns[item.pattern]
    patterns[item.pattern] = item.action
  }
  return result
}

function hooks(list: NonNullable<Settings["hooks"]>[]): NonNullable<ConfigAIOven.Info["hooks"]> {
  const events = ["PreToolUse", "PostToolUse", "Stop"] as const
  return Object.fromEntries(
    events.map((event) => [
      event,
      list.flatMap((byEvent) =>
        (byEvent[event] ?? []).flatMap((entry) =>
          entry.hooks.flatMap((hook) =>
            hook.type === "command" && hook.command
              ? [{ matcher: entry.matcher || undefined, command: hook.command, timeout: hook.timeout }]
              : [],
          ),
        ),
      ),
    ]),
  )
}

/** Merge into config permissions: a plain action becomes `{"*": action}` so imported patterns add to it, never replace it. */
export function mergePermission(
  base: ConfigPermissionV1.Info | undefined,
  imported: Record<string, Record<string, ConfigPermissionV1.Action>>,
) {
  const result: Record<string, ConfigPermissionV1.Rule> = { ...base }
  for (const [key, patterns] of Object.entries(imported)) {
    const existing = result[key]
    result[key] = { ...(typeof existing === "string" ? { "*": existing } : existing), ...patterns }
  }
  return result as ConfigPermissionV1.Info
}
