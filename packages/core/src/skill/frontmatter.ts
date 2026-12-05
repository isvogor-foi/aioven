export * as SkillFrontmatter from "./frontmatter"

import { AIOvenDefaults } from "../aioven"

/**
 * Reads Claude Code compatible SKILL.md frontmatter into the camelCase `Skill.Info` fields.
 * Unknown keys are ignored and malformed values dropped, so every skill on disk keeps loading.
 */
export function parse(data: Record<string, unknown>) {
  const context = data.context === "fork" ? ("fork" as const) : undefined
  const tier = AIOvenDefaults.TIERS.find((item) => item === data.tier)
  const disabled = flag(data["disable-model-invocation"])
  return strip({
    whenToUse: text(data.when_to_use),
    argumentHint: text(data["argument-hint"]),
    arguments: list(data.arguments),
    modelInvocable: disabled === undefined ? undefined : !disabled,
    slash: flag(data.slash) ?? flag(data["user-invocable"]),
    allowedTools: list(data["allowed-tools"]),
    disallowedTools: list(data["disallowed-tools"]),
    model: text(data.model),
    effort: text(data.effort),
    context,
    agent: text(data.agent),
    background: flag(data.background),
    paths: list(data.paths),
    compatibility: text(data.compatibility),
    skills: list(data.skills),
    tier,
    budget: typeof data.budget === "number" && data.budget > 0 ? data.budget : undefined,
    requiresTools: list(data["requires-tools"]),
  })
}

/**
 * Why a skill cannot run here, or undefined when it can.
 * `tools` is the set of tool names the session has; omit it to skip the requires-tools check.
 */
export function incompatible(
  skill: { compatibility?: string; requiresTools?: ReadonlyArray<string> },
  tools?: ReadonlySet<string>,
) {
  const host = skill.compatibility?.toLowerCase()
  const phrase = host && AIOvenDefaults.FOREIGN_HOSTS.find((item) => host.includes(item))
  if (phrase) return `needs ${phrase}`
  const missing = tools ? (skill.requiresTools ?? []).filter((tool) => !tools.has(tool)) : []
  if (missing.length > 0) return `needs tools: ${missing.join(", ")}`
  return undefined
}

/** A YAML list, or a string separated by commas or spaces outside parentheses (`Bash(git add *), Read`). */
export function list(value: unknown) {
  if (Array.isArray(value)) {
    const items = value.filter((item): item is string => typeof item === "string" && item.trim() !== "")
    return items.length > 0 ? items.map((item) => item.trim()) : undefined
  }
  if (typeof value !== "string") return undefined
  const items = [...value.matchAll(/[^\s,(]+(?:\([^)]*\))?/g)].map((match) => match[0])
  return items.length > 0 ? items : undefined
}

/** CC booleans: true/false/yes/no/on/off/1/0 in any case. */
export function flag(value: unknown) {
  if (typeof value === "boolean") return value
  const normalized = String(value).toLowerCase()
  if (["true", "yes", "on", "1"].includes(normalized)) return true
  if (["false", "no", "off", "0"].includes(normalized)) return false
  return undefined
}

function text(value: unknown) {
  return typeof value === "string" && value.trim() !== "" ? value.trim() : undefined
}

// Optional schema keys reject explicit undefined, so drop them.
function strip<T extends Record<string, unknown>>(input: T) {
  return Object.fromEntries(Object.entries(input).filter((entry) => entry[1] !== undefined)) as {
    [K in keyof T]?: Exclude<T[K], undefined>
  }
}
