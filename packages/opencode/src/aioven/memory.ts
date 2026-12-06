export * as AIOvenMemory from "./memory"

import path from "path"
import { Global } from "@opencode-ai/core/global"

/** Index lines kept in the system prompt; the rest of MEMORY.md is still on disk. */
const INDEX_LINES = 200

/** Per-project memory folder (outside the repo, like Claude Code's auto memory). */
export function dir(projectID: string) {
  return path.join(Global.Path.data, "memory", projectID)
}

/**
 * System-prompt part: the current index, plus how to save memories for agents that may write (recipe may not edit
 * outside its plans). Changes only when the index changes.
 */
export async function system(projectID: string, options: { write: boolean } = { write: true }) {
  const folder = dir(projectID)
  const index = await Bun.file(path.join(folder, "MEMORY.md"))
    .text()
    .catch(() => "")
  const lines = index.split("\n")
  const save = options.write
    ? `Save a memory when you learn something that will matter in a later session and is not in the code or git history: the user's preferences and corrections, project decisions and constraints, where external things live. Do not save secrets, code structure, or what only matters now.
One fact per file (short kebab-case name, .md), then add one line to ${path.join(folder, "MEMORY.md")}: "- [Title](file.md) — hook". Update or delete a memory that turned out wrong instead of adding a duplicate.`
    : "Read these notes when relevant; bake saves new ones."
  return `# Memory
You have a persistent memory folder for this project: ${folder}
${save}
${lines.some((line) => line.trim()) ? `## MEMORY.md\n${lines.slice(0, INDEX_LINES).join("\n").trim()}${lines.length > INDEX_LINES ? "\n(index truncated; read MEMORY.md for the rest)" : ""}` : "MEMORY.md is empty."}`
}
