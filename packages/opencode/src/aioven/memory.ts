export * as AIOvenMemory from "./memory"

import path from "path"
import { Global } from "@opencode-ai/core/global"

/** Index lines kept in the system prompt; the rest of MEMORY.md is still on disk. */
const INDEX_LINES = 200

/** Per-project memory folder (outside the repo, like Claude Code's auto memory). */
export function dir(projectID: string) {
  return path.join(Global.Path.data, "memory", projectID)
}

/** System-prompt part: how to use memory, plus the current index. Changes only when the index changes. */
export async function system(projectID: string) {
  const folder = dir(projectID)
  const index = await Bun.file(path.join(folder, "MEMORY.md"))
    .text()
    .catch(() => "")
  const lines = index.split("\n")
  return `# Memory
You have a persistent memory folder for this project: ${folder}
Save a memory when you learn something that will matter in a later session and is not in the code or git history: the user's preferences and corrections, project decisions and constraints, where external things live. Do not save secrets, code structure, or what only matters now.
One fact per file (short kebab-case name, .md), then add one line to ${path.join(folder, "MEMORY.md")}: "- [Title](file.md) — hook". Update or delete a memory that turned out wrong instead of adding a duplicate.
${lines.some((line) => line.trim()) ? `## MEMORY.md\n${lines.slice(0, INDEX_LINES).join("\n").trim()}${lines.length > INDEX_LINES ? "\n(index truncated; read MEMORY.md for the rest)" : ""}` : "MEMORY.md is empty."}`
}
