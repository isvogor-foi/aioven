export * as AIOvenHooks from "./hooks"

import type { Hooks, PluginInput } from "@opencode-ai/plugin"
import { Option, Schema } from "effect"
import { ConfigAIOven } from "@opencode-ai/core/config/aioven"

type Event = "PreToolUse" | "PostToolUse" | "Stop"
type HookConfig = NonNullable<ConfigAIOven.Info["hooks"]>
const decodeSettings = Schema.decodeUnknownOption(ConfigAIOven.Info)

/**
 * Run the hooks for one event, Claude Code style: each gets `payload` as JSON on stdin; exit 2 stops the chain and
 * returns stderr as `feedback`; other non-zero exits are reported but do not block.
 */
export async function run(
  hooks: ReadonlyArray<ConfigAIOven.Hook> | undefined,
  input: { event: Event; tool?: string; directory: string; payload: Record<string, unknown> },
) {
  const failures: string[] = []
  for (const hook of (hooks ?? []).filter((hook) => matches(hook.matcher, input.tool))) {
    const proc = Bun.spawn(process.platform === "win32" ? ["cmd", "/c", hook.command] : ["sh", "-c", hook.command], {
      cwd: input.directory,
      stdin: new TextEncoder().encode(
        JSON.stringify({ hook_event_name: input.event, cwd: input.directory, ...input.payload }),
      ),
      stdout: "pipe",
      stderr: "pipe",
      env: { ...process.env, CLAUDE_PROJECT_DIR: input.directory, AIOVEN_PROJECT_DIR: input.directory },
      timeout: (hook.timeout ?? 60) * 1000,
    })
    const [code, stderr] = await Promise.all([proc.exited, new Response(proc.stderr).text()])
    if (code === 2)
      return { feedback: stderr.trim() || `${input.event} hook \`${hook.command}\` exited with 2`, failures }
    if (code !== 0) failures.push(`${input.event} hook \`${hook.command}\` exited with ${code}: ${stderr.trim()}`)
  }
  return { feedback: undefined, failures }
}

/** Case-insensitive regex on the tool name, so Claude Code matchers like `Bash|Edit` work; empty or `*` = all. */
export function matches(matcher: string | undefined, tool: string | undefined) {
  if (!matcher || matcher === "*" || tool === undefined) return true
  return new RegExp(`^(?:${matcher})$`, "i").test(tool)
}

/** Built-in plugin for `aioven.hooks.PreToolUse` / `PostToolUse` (Stop runs in the session loop). */
export async function plugin(input: PluginInput): Promise<Hooks> {
  const state: { hooks?: HookConfig } = {}
  return {
    config: async (config) => {
      // the plugin SDK's Config type predates `aioven`; decode the section instead of trusting its shape
      state.hooks = Option.getOrUndefined(decodeSettings(Reflect.get(config, "aioven")))?.hooks
    },
    "tool.execute.before": async (call, output) => {
      if (!state.hooks?.PreToolUse?.length) return
      const result = await run(state.hooks?.PreToolUse, {
        event: "PreToolUse",
        tool: call.tool,
        directory: input.directory,
        payload: { session_id: call.sessionID, tool_name: call.tool, tool_input: output.args },
      })
      if (result.feedback !== undefined) throw new Error(`Blocked by a PreToolUse hook: ${result.feedback}`)
    },
    "tool.execute.after": async (call, output) => {
      // some callers pass no output (e.g. a failed subtask)
      if (!state.hooks?.PostToolUse?.length || !output) return
      const result = await run(state.hooks?.PostToolUse, {
        event: "PostToolUse",
        tool: call.tool,
        directory: input.directory,
        payload: {
          session_id: call.sessionID,
          tool_name: call.tool,
          tool_input: call.args,
          tool_response: output.output,
        },
      })
      if (result.feedback !== undefined)
        output.output = `${output.output}\n\n<hook_feedback event="PostToolUse">\n${result.feedback}\n</hook_feedback>`
    },
  }
}
