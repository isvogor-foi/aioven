import path from "path"
import { AIOvenSkills } from "@/aioven/skills"
import { Effect, Schema } from "effect"
import { Ripgrep } from "@opencode-ai/core/ripgrep"
import { Skill } from "../skill"
import { Permission } from "@/permission"
import { InstanceState } from "@/effect/instance-state"
import * as Tool from "./tool"
import DESCRIPTION from "./skill.txt"

export const Parameters = Schema.Struct({
  name: Schema.String.annotate({ description: "The name of the skill from available_skills" }),
})

export const SkillTool = Tool.define(
  "skill",
  Effect.gen(function* () {
    const skill = yield* Skill.Service
    const ripgrep = yield* Ripgrep.Service
    const permission = yield* Permission.Service

    return {
      description: DESCRIPTION,
      parameters: Parameters,
      execute: (params: Schema.Schema.Type<typeof Parameters>, ctx: Tool.Context) =>
        Effect.gen(function* () {
          const info = yield* skill
            .require(params.name)
            .pipe(Effect.catchTag("Skill.NotFoundError", (error) => Effect.die(new Error(error.message))))
          if (info.modelInvocable === false)
            return yield* Effect.die(new Error(`Skill "${info.name}" can only be run by the user (/${info.name})`))
          if (info.incompatible)
            return yield* Effect.die(new Error(`Skill "${info.name}" cannot run here: ${info.incompatible}`))

          yield* ctx.ask({
            permission: "skill",
            patterns: [params.name],
            always: [params.name],
            metadata: {},
          })
          // the skill's allowed-tools / disallowed-tools apply until the session goes idle
          yield* permission.grant(ctx.sessionID, Skill.grant(info, (yield* InstanceState.context).directory))

          const dir = path.dirname(info.location)
          const base = dir
          // bundled skills have no directory; searching "." would list the project's files as skill files
          const bundled = info.location === AIOvenSkills.LOCATION
          const files = bundled
            ? []
            : yield* ripgrep.find({
                cwd: dir,
                pattern: "!**/SKILL.md",
                hidden: true,
                follow: false,
                signal: ctx.abort,
                limit: 10,
              })

          return {
            title: `Loaded skill: ${info.name}`,
            output: [
              `<skill_content name="${info.name}">`,
              `# Skill: ${info.name}`,
              "",
              info.content.trim(),
              "",
              ...(bundled
                ? ["This skill is bundled with AIOven and has no files."]
                : [
                    `Base directory for this skill: ${base}`,
                    "Relative paths in this skill (e.g., scripts/, reference/) are relative to this base directory.",
                    "Note: file list is sampled.",
                    "",
                    "<skill_files>",
                    files.map((file) => `<file>${path.resolve(dir, file.path)}</file>`).join("\n"),
                    "</skill_files>",
                  ]),
              "</skill_content>",
            ].join("\n"),
            metadata: {
              name: info.name,
              dir,
            },
          }
        }).pipe(Effect.orDie),
    }
  }),
)
