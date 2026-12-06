export * as ConfigAIOven from "./aioven"

import { Schema } from "effect"
import { PositiveInt } from "../schema"

/** One shell hook, Claude Code style: the event arrives as JSON on stdin; exit 2 blocks or feeds stderr back. */
export const Hook = Schema.Struct({
  matcher: Schema.optional(Schema.String).annotate({
    description: "Regex on the tool name, case-insensitive (e.g. \"bash|edit\"); omitted or \"*\" matches all tools",
  }),
  command: Schema.String.annotate({ description: "Shell command, run in the project directory" }),
  timeout: Schema.optional(PositiveInt).annotate({ description: "Seconds before the hook is killed (default 60)" }),
})
export type Hook = Schema.Schema.Type<typeof Hook>

const hookList = (description: string) =>
  Schema.optional(Schema.mutable(Schema.Array(Hook))).annotate({ description })

/** AIOven harness settings; one shape shared by v1 and V2 config so migration keeps them. */
export const Info = Schema.Struct({
  tiers: Schema.optional(
    Schema.Struct({
      small: Schema.optional(Schema.String),
      medium: Schema.optional(Schema.String),
      large: Schema.optional(Schema.String),
    }),
  ).annotate({ description: "Model for each tier, in provider/model format" }),
  terse: Schema.optional(Schema.Literals(["off", "lite", "full", "ultra"])).annotate({
    description: "How compactly agents write and think (default: ultra)",
  }),
  theme: Schema.optional(Schema.String).annotate({
    description: "Colour theme of the AIOven terminal client (blue, midnight, mono, light)",
  }),
  agents: Schema.optional(
    Schema.Record(
      Schema.String,
      Schema.Struct({
        tier: Schema.optional(Schema.Literals(["small", "medium", "large"])),
        model: Schema.optional(Schema.String).annotate({
          description: "Model for this agent (provider/model); empty = use its tier's model",
        }),
        budget: Schema.optional(PositiveInt).annotate({ description: "Soft token budget per run" }),
      }),
    ),
  ),
  mcpToolSearch: Schema.optional(Schema.Number).annotate({
    description:
      "With more MCP tools than this, the model gets a search tool and loads MCP tools on demand instead of every schema up front (default 15; 0 = always send all)",
  }),
  statusLine: Schema.optional(
    Schema.Struct({
      command: Schema.String,
      interval: Schema.optional(Schema.Number),
    }),
  ).annotate({
    description:
      "Terminal status line: a shell command run every `interval` seconds (default 5) with session JSON on stdin; its first stdout line is shown on the right of the status bar",
  }),
  idleCompact: Schema.optional(
    Schema.Struct({
      minutes: Schema.Number,
      minTokens: Schema.optional(Schema.Number),
    }),
  ).annotate({
    description:
      "Compact a main session after it has been idle this many minutes (the prompt cache has expired by then) if its last request was at least minTokens (default 50000). Costs one summary request; off by default",
  }),
  memory: Schema.optional(Schema.Boolean).annotate({
    description: "Auto memory: main agents keep notes for this project in a memory folder with a MEMORY.md index (default true)",
  }),
  claudeSettings: Schema.optional(Schema.Boolean).annotate({
    description:
      "Also apply Claude Code settings.json (~/.claude, .claude/settings.json, .claude/settings.local.json): permissions allow/ask/deny and PreToolUse/PostToolUse/Stop hooks",
  }),
  hooks: Schema.optional(
    Schema.Struct({
      PreToolUse: hookList("Before a tool runs; exit 2 blocks it and stderr tells the model why"),
      PostToolUse: hookList("After a tool succeeds; exit 2 appends stderr to the tool result"),
      Stop: hookList(
        "When the agent would finish a turn; exit 2 sends stderr back as feedback and the agent continues (up to 3 times)",
      ),
    }),
  ).annotate({ description: "Shell hooks at agent lifecycle events (Claude Code semantics)" }),
}).annotate({ description: "AIOven harness settings: model tiers, terse mode and per-agent budgets" })
export type Info = Schema.Schema.Type<typeof Info>
