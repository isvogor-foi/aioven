export * as AIOvenDefaults from "./aioven"

export type Tier = "small" | "medium" | "large"
export const TIERS: readonly Tier[] = ["small", "medium", "large"]

// Smallest tier that is good enough for each agent; budgets are soft (panel colour only).
export const AGENTS: Record<string, { tier: Tier; budget: number }> = {
  bake: { tier: "medium", budget: 200_000 },
  recipe: { tier: "medium", budget: 200_000 },
  pantry: { tier: "small", budget: 50_000 },
  taster: { tier: "medium", budget: 80_000 },
  thermometer: { tier: "small", budget: 40_000 },
  cookbook: { tier: "small", budget: 50_000 },
  // Hidden helpers: session titles and summaries are cheap work.
  title: { tier: "small", budget: 10_000 },
  summary: { tier: "small", budget: 20_000 },
}

export const FALLBACK_BUDGET = { primary: 200_000, subagent: 50_000 }

// Reasoning effort per tier, used only when the model offers that variant.
export const VARIANT: Record<Tier, string> = { small: "low", medium: "low", large: "medium" }

export function budget(
  settings: { agents?: Record<string, { budget?: number } | undefined> } | undefined,
  name: string,
  subagent: boolean,
) {
  return (
    settings?.agents?.[name]?.budget ??
    AGENTS[name]?.budget ??
    (subagent ? FALLBACK_BUDGET.subagent : FALLBACK_BUDGET.primary)
  )
}

export function tier(
  settings: { agents?: Record<string, { tier?: Tier } | undefined> } | undefined,
  name: string,
): Tier | undefined {
  return settings?.agents?.[name]?.tier ?? AGENTS[name]?.tier
}

// Skills the user removed; synced from Claude.ai, so excluded instead of deleted.
export const EXCLUDED_SKILLS: readonly string[] = ["morning", "import-memory"]

// Hosts named in a skill's `compatibility` that AIOven is not: skills that need them are hidden (lowercase).
export const FOREIGN_HOSTS: readonly string[] = [
  "cowork",
  "claude desktop app",
  "claude in chrome",
  "cloud sessions only",
  "claude.ai sessions",
]

export type Terse = "off" | "lite" | "full" | "ultra"

const CLARITY = `Plain language (no compression) for: security warnings, irreversible actions, multi-step orders where dropped words risk misreading, or when the user asks to clarify. Resume after.
Code, file contents, commits, PRs, errors (quoted exact): write normal.`

const TERSE: Record<Exclude<Terse, "off">, string> = {
  lite: `# Style: caveman lite
No filler, hedging, pleasantries. Keep articles + full sentences. Professional but tight.
${CLARITY}`,
  full: `# Style: caveman
Talk terse like smart caveman. All technical substance stay, only fluff die.
Drop articles, filler (just/really/basically), pleasantries, hedging. Fragments ok. Short synonyms. Technical terms exact.
Pattern: [thing] [action] [reason]. [next step].
Subagent messages: "files:", "found:", "fail:" lines only.
${CLARITY}`,
  ultra: `# Style: caveman ultra
Max compression. Abbreviate prose words (DB/auth/config/req/res/fn/impl), strip conjunctions, arrows for causality (X → Y), one word when one word enough.
Never abbreviate code symbols, function/API names, error strings.
Reasoning: shortest path, no recap, no second-guessing.
Subagent messages: "files:", "found:", "fail:" lines only.
${CLARITY}`,
}

/** Caveman rules (from the user's caveman skill); on by default at ultra, "off" disables. */
export function style(level: Terse | undefined) {
  const chosen = level ?? "ultra"
  if (chosen === "off") return
  return TERSE[chosen]
}
