export * as SkillInvoker from "./invoker"

import path from "path"
import { Context, Duration, Effect, Layer, Schema } from "effect"
import { ChildProcess } from "effect/unstable/process"
import { AgentV2 } from "../agent"
import { Config } from "../config"
import { makeLocationNode } from "../effect/app-node"
import { Location } from "../location"
import { PermissionV2 } from "../permission"
import { AppProcess } from "../process"
import { SkillV2 } from "../skill"
import { SkillInvocation } from "./invocation"
import { SkillScope } from "./scope"
import { SessionSchema } from "../session/schema"
import { SkillFork } from "./fork"

const COMMAND_TIMEOUT = Duration.minutes(2)

export class CommandError extends Schema.TaggedErrorClass<CommandError>()("SkillInvoker.CommandError", {
  skill: Schema.String,
  command: Schema.String,
  message: Schema.String,
}) {}

export type Prepared = {
  /** skill body with arguments substituted and command output injected */
  readonly text: string
  readonly rules: SkillScope.Grant
}

export interface Interface {
  /** Render a skill for one invocation, running its `!` commands only when permissions already allow them. */
  readonly prepare: (input: {
    readonly skill: SkillV2.Info
    readonly args: string
    readonly sessionID: string
    readonly agent?: string
  }) => Effect.Effect<Prepared, CommandError>
  /** Prepare an inline skill and grant its tool rules to the Session until the drain ends. */
  readonly inline: (input: {
    readonly skill: SkillV2.Info
    readonly args: string
    readonly sessionID: string
    readonly agent?: string
  }) => Effect.Effect<Prepared, CommandError>
  /**
   * Run a `context: fork` skill in a child Session that sees no parent history and wait for its answer.
   * Foreground only; interrupting the caller interrupts the child. A crash fails the call, never retries.
   */
  readonly fork: (input: {
    readonly skill: SkillV2.Info
    readonly args: string
    readonly sessionID: SessionSchema.ID
    readonly agent?: string
  }) => Effect.Effect<SkillFork.Forked, CommandError | SkillFork.ForkError>
}

export class Service extends Context.Service<Service, Interface>()("@opencode/v2/SkillInvoker") {}

const layer = Layer.effect(
  Service,
  Effect.gen(function* () {
    const location = yield* Location.Service
    const agents = yield* AgentV2.Service
    const config = yield* Config.Service
    const appProcess = yield* AppProcess.Service
    const scope = yield* SkillScope.Service
    const forks = yield* SkillFork.Service

    const prepare = Effect.fn("SkillInvoker.prepare")(function* (input: Parameters<Interface["prepare"]>[0]) {
      const variables = {
        CLAUDE_SKILL_DIR: path.dirname(input.skill.location),
        CLAUDE_PROJECT_DIR: location.directory,
        CLAUDE_SESSION_ID: input.sessionID,
      }
      const body = SkillInvocation.render(input.skill, {
        args: input.args,
        sessionID: input.sessionID,
        projectDir: location.directory,
      })
      const rules = SkillInvocation.rules(input.skill, variables)
      const commands = SkillInvocation.commands(body)
      if (commands.length === 0) return { text: body, rules }

      // Injected commands never prompt: each must already be allowed by the agent or the skill's allowed-tools,
      // and a deny from the agent or the skill's disallowed-tools always wins.
      const agentRules = (yield* agents.resolve(input.agent))?.permissions ?? []
      const blocked = commands.find(
        (command) =>
          PermissionV2.evaluate("bash", command, agentRules).effect === "deny" ||
          PermissionV2.evaluate("bash", command, rules.restrict).effect === "deny" ||
          PermissionV2.evaluate("bash", command, agentRules, rules.allow).effect !== "allow",
      )
      if (blocked !== undefined)
        return yield* new CommandError({
          skill: input.skill.name,
          command: blocked,
          message: `not pre-approved; add Bash(${blocked}) to the skill's allowed-tools`,
        })
      const entries = yield* config.entries()
      const shell =
        Object.assign({}, ...entries.flatMap((entry) => (entry.type === "document" ? [entry.info] : []))).shell ??
        (process.platform === "win32" ? (process.env.COMSPEC ?? "cmd.exe") : "/bin/sh")
      const outputs = new Map<string, string>()
      for (const command of commands) {
        const result = yield* appProcess
          .run(ChildProcess.make(command, [], { cwd: location.directory, shell, stdin: "ignore" }), {
            combineOutput: true,
            timeout: COMMAND_TIMEOUT,
          })
          .pipe(
            Effect.mapError(
              (error) => new CommandError({ skill: input.skill.name, command, message: String(error.message) }),
            ),
          )
        const output = (result.output ?? result.stdout).toString().trimEnd()
        if (result.exitCode !== 0)
          return yield* new CommandError({
            skill: input.skill.name,
            command,
            message: `exited with ${result.exitCode}${output ? `: ${output}` : ""} (append "|| true" to tolerate failure)`,
          })
        outputs.set(command, output)
      }
      return { text: SkillInvocation.inject(body, outputs), rules }
    })

    const fork = Effect.fn("SkillInvoker.fork")(function* (input: Parameters<Interface["fork"]>[0]) {
      const prepared = yield* prepare(input)
      return yield* forks.run({
        parentID: input.sessionID,
        skill: input.skill,
        text: prepared.text,
        rules: prepared.rules,
        agent: input.agent,
      })
    })

    return Service.of({
      fork,
      prepare,
      inline: Effect.fn("SkillInvoker.inline")(function* (input) {
        const prepared = yield* prepare(input)
        yield* scope.grant(input.sessionID, prepared.rules)
        return prepared
      }),
    })
  }),
)

export const node = makeLocationNode({
  service: Service,
  layer,
  deps: [
    Location.node,
    AgentV2.node,
    Config.node,
    AppProcess.node,
    SkillScope.node,
    SkillFork.node,
  ],
})
