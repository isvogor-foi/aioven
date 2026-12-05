export * as SkillInvocation from "./invocation"

import path from "path"
import type { Skill } from "@opencode-ai/schema/skill"
import type { PermissionV2 } from "../permission"

/**
 * Pure parts of running a skill, with Claude Code semantics so copied skills behave the same:
 * argument substitution, `!` command extraction, and allowed/disallowed tools as permission rules.
 */

export type Context = {
  readonly args: string
  readonly sessionID: string
  readonly projectDir: string
}

/** Substitute arguments and `${CLAUDE_*}` variables. `$0` is the first argument (CC, not OpenCode's `$1`). */
export function render(
  skill: { readonly content: string; readonly location: string; readonly arguments?: ReadonlyArray<string> },
  context: Context,
) {
  const args = split(context.args)
  const named = new Map((skill.arguments ?? []).map((name, index) => [name, args[index] ?? ""]))
  const variables: Record<string, string> = {
    CLAUDE_SKILL_DIR: path.dirname(skill.location),
    CLAUDE_PROJECT_DIR: context.projectDir,
    CLAUDE_SESSION_ID: context.sessionID,
  }
  const state = { used: false }
  const body = skill.content.replace(
    /\\\$|\$\{(\w+)\}|\$ARGUMENTS\[(\d+)\]|\$ARGUMENTS|\$(\d+)|\$([A-Za-z_]\w*)/g,
    (match, variable?: string, indexed?: string, positional?: string, name?: string) => {
      if (match === "\\$") return "$"
      if (variable !== undefined) return variables[variable] ?? match
      if (match === "$ARGUMENTS") {
        state.used = true
        return context.args
      }
      const index = indexed ?? positional
      if (index !== undefined) {
        state.used = true
        // an unmatched positional stays literal, as in CC
        return args[Number(index)] ?? match
      }
      if (name !== undefined && named.has(name)) {
        state.used = true
        return named.get(name) ?? ""
      }
      return match
    },
  )
  if (state.used || context.args.trim() === "") return body
  return `${body}\n\nARGUMENTS: ${context.args}`
}

/** Shell-style split that keeps quoted groups: `"hello world" second` → [hello world, second]. */
export function split(input: string) {
  return [...input.matchAll(/"([^"]*)"|'([^']*)'|(\S+)/g)].map((match) => match[1] ?? match[2] ?? match[3])
}

const INLINE = /(^|\s)!`([^`]+)`/g
const FENCED = /^```!\s*\n([\s\S]*?)\n```\s*$/gm

/** Commands to run before the skill reaches the model: inline `` !`cmd` `` and fenced ```` ```! ```` blocks. */
export function commands(body: string) {
  return [
    ...[...body.matchAll(FENCED)].map((match) => match[1]),
    ...[...body.matchAll(INLINE)].map((match) => match[2]),
  ]
}

/** Replace each command with its output, once and without re-scanning, in the order `commands` returned them. */
export function inject(body: string, outputs: ReadonlyMap<string, string>) {
  return body
    .replace(FENCED, (match, command: string) => outputs.get(command) ?? match)
    .replace(INLINE, (match, lead: string, command: string) =>
      outputs.has(command) ? `${lead}${outputs.get(command)}` : match,
    )
}

// Claude Code tool names whose V2 permission action differs from the lowercased name.
const ACTIONS: Record<string, string> = {
  Write: "edit",
  MultiEdit: "edit",
  NotebookEdit: "edit",
}

/**
 * `allowed-tools` as allow rules and `disallowed-tools` as whole-tool deny rules (a specifier on a
 * disallowed tool still removes the whole tool, as in CC), shaped as a SkillScope grant.
 */
export function rules(skill: Pick<Skill.Info, "allowedTools" | "disallowedTools">, variables: Record<string, string>) {
  const parse = (entry: string) => {
    const match = entry.match(/^([\w*]+)(?:\((.*)\))?$/)
    if (!match) return undefined
    const resource = (match[2] ?? "*").replace(/\$\{(\w+)\}/g, (all, name: string) => variables[name] ?? all)
    return { action: ACTIONS[match[1]] ?? match[1].toLowerCase(), resource: resource.replace(/^"(.*)"/, "$1") }
  }
  const allow = (skill.allowedTools ?? []).flatMap((entry) => {
    const rule = parse(entry)
    return rule ? [{ ...rule, effect: "allow" as const }] : []
  })
  const deny = (skill.disallowedTools ?? []).flatMap((entry) => {
    const rule = parse(entry)
    return rule ? [{ action: rule.action, resource: "*", effect: "deny" as const }] : []
  })
  return { allow, restrict: deny } satisfies { allow: PermissionV2.Ruleset; restrict: PermissionV2.Ruleset }
}

/** The model-facing text for a loaded skill; `body` is the prepared text, `files` a sample of its supporting files. */
export function format(skill: { readonly name: string; readonly location: string }, body: string, files: ReadonlyArray<string>) {
  return [
    `<skill_content name="${skill.name}">`,
    `# Skill: ${skill.name}`,
    "",
    body.trim(),
    "",
    `Base directory for this skill: ${path.dirname(skill.location)}`,
    "Relative paths in this skill (e.g., scripts/, reference/) are relative to this base directory.",
    "Note: file list is sampled.",
    "",
    "<skill_files>",
    ...files.map((file) => `<file>${file}</file>`),
    "</skill_files>",
    "</skill_content>",
  ].join("\n")
}
