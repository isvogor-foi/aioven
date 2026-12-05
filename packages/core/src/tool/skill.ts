export * as SkillTool from "./skill"

import path from "path"
import { ToolFailure } from "@opencode-ai/llm"
import { Effect, Layer, Schema } from "effect"
import { makeLocationNode } from "../effect/app-node"
import { FSUtil } from "../fs-util"
import { SkillV2 } from "../skill"
import { SkillFrontmatter } from "../skill/frontmatter"
import { SkillInvocation } from "../skill/invocation"
import { SkillFork } from "../skill/fork"
import { SkillInvoker } from "../skill/invoker"
import { PermissionV2 } from "../permission"
import { ToolRegistry } from "./registry"
import { Tool } from "./tool"
import { Tools } from "./tools"

export const name = "skill"
const FILE_LIMIT = 10

export const Input = Schema.Struct({
  name: Schema.String.annotate({ description: "The name of the skill from the available skills list" }),
  args: Schema.optional(Schema.String).annotate({
    description: "Arguments for the skill, as the user would type them after /name",
  }),
})

export const Output = Schema.Struct({
  name: Schema.String,
  directory: Schema.String,
  output: Schema.String,
})

export const description = [
  "Load a specialized skill when the task at hand matches one of the available skills in the system context.",
  "",
  "Use this tool to inject the skill's instructions and resources into the current conversation. The output may contain detailed workflow guidance as well as references to scripts, files, etc. in the same directory as the skill.",
  "",
  "The skill name must match one of the available skills in the system context.",
].join("\n")

/** `body` is the prepared skill text (arguments substituted, command output injected); defaults to the raw content. */
export const toModelOutput = (skill: SkillV2.Info, files: ReadonlyArray<string>, body = skill.content) =>
  SkillInvocation.format(skill, body, files)

const unableToLoad = (name: string, error?: unknown) =>
  new ToolFailure({ message: `Unable to load skill ${name}`, error })

const layer = Layer.effectDiscard(
  Effect.gen(function* () {
    const tools = yield* Tools.Service
    const fs = yield* FSUtil.Service
    const skills = yield* SkillV2.Service
    const permission = yield* PermissionV2.Service
    const invoker = yield* SkillInvoker.Service
    yield* tools
      .register({
        [name]: Tool.make({
          description,
          input: Input,
          output: Output,
          toModelOutput: ({ output }) => [{ type: "text", text: output.output }],
          execute: (input, context) =>
            Effect.gen(function* () {
              // permission is asserted below; here only hide slash-only and incompatible skills
              const skill = (yield* skills.list()).find(
                (skill) =>
                  skill.name === input.name &&
                  skill.modelInvocable !== false &&
                  SkillFrontmatter.incompatible(skill) === undefined,
              )
              if (!skill) return yield* unableToLoad(input.name)
              return yield* Effect.gen(function* () {
                yield* permission.assert({
                  action: name,
                  resources: [skill.name],
                  save: [skill.name],
                  sessionID: context.sessionID,
                  agent: context.agent,
                  source: { type: "tool", messageID: context.assistantMessageID, callID: context.toolCallID },
                })
                const directory = path.dirname(skill.location)
                const invocation = { skill, args: input.args ?? "", sessionID: context.sessionID, agent: context.agent }
                if (skill.context === "fork") {
                  const forked = yield* invoker.fork(invocation)
                  return {
                    name: skill.name,
                    directory,
                    output: `<skill_result name="${skill.name}" session="${forked.sessionID}">\n${forked.text}\n</skill_result>`,
                  }
                }
                const prepared = yield* invoker.inline(invocation)
                const files =
                  path.basename(skill.location) === "SKILL.md"
                    ? (yield* fs.glob("**/*", { cwd: directory, absolute: true, include: "file", dot: true }))
                        .filter((file) => path.basename(file) !== "SKILL.md")
                        .toSorted()
                        .slice(0, FILE_LIMIT)
                    : []
                return {
                  name: skill.name,
                  directory,
                  output: toModelOutput(skill, files, prepared.text),
                }
              }).pipe(
                Effect.mapError((error) =>
                  error instanceof SkillInvoker.CommandError
                    ? new ToolFailure({ message: `Skill ${error.skill}: command \`${error.command}\` ${error.message}`, error })
                    : error instanceof SkillFork.ForkError
                      ? new ToolFailure({ message: `Skill ${error.skill}: ${error.message}`, error })
                      : unableToLoad(input.name, error),
                ),
              )
            }),
        }),
      })
      .pipe(Effect.orDie)
  }),
)

export const node = makeLocationNode({
  name: "tool/skill",
  layer,
  deps: [ToolRegistry.node, FSUtil.node, SkillV2.node, PermissionV2.node, SkillInvoker.node],
})
