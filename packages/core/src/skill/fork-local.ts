export * as SkillForkLocal from "./fork-local"

import { Effect, Layer } from "effect"
import { AgentV2 } from "../agent"
import { makeGlobalNode } from "../effect/app-node"
import { ModelV2 } from "../model"
import { SessionV2 } from "../session"
import { SessionExecution } from "../session/execution"
import { SessionSchema } from "../session/schema"
import { SessionStore } from "../session/store"
import { SkillFork } from "./fork"
import { SkillInvocation } from "./invocation"
import { SkillScope } from "./scope"

// oven → forked skill → a skill that fork listed in `skills:`; nothing deeper
const MAX_FORK_DEPTH = 2

const layer = Layer.effectDiscard(
  Effect.gen(function* () {
    const registry = yield* SkillFork.Service
    const sessions = yield* SessionV2.Service
    const store = yield* SessionStore.Service
    const execution = yield* SessionExecution.Service
    const scope = yield* SkillScope.Service

    const depth: (sessionID: SessionSchema.ID) => Effect.Effect<number> = Effect.fnUntraced(function* (sessionID) {
      const parentID = (yield* store.get(sessionID))?.parentID
      return parentID ? 1 + (yield* depth(parentID)) : 0
    })

    yield* registry.register({
      run: Effect.fn("SkillFork.run")(function* (input) {
        const failure = (message: string) => new SkillFork.ForkError({ skill: input.skill.name, message })
        const parent = yield* store.get(input.parentID)
        if (!parent) return yield* failure(`session ${input.parentID} not found`)
        if ((yield* depth(parent.id)) >= MAX_FORK_DEPTH) return yield* failure("forks may not nest deeper")
        const model = input.skill.model ? ModelV2.parse(input.skill.model) : undefined
        const agent = input.skill.agent ?? input.agent ?? parent.agent
        const child = yield* sessions.create({
          parentID: parent.id,
          location: parent.location,
          agent: agent ? AgentV2.ID.make(agent) : undefined,
          model: model ? { id: model.modelID, providerID: model.providerID } : parent.model,
        })
        // the fork gets its skill's tools and may load only the skills it lists (a restriction: it can only deny)
        yield* scope.grant(child.id, {
          allow: input.rules.allow,
          restrict: [
            ...input.rules.restrict,
            { action: "skill", resource: "*", effect: "deny" },
            ...(input.skill.skills ?? []).map((name) => ({ action: "skill", resource: name, effect: "allow" as const })),
          ],
        })
        yield* sessions
          .prompt({
            sessionID: child.id,
            prompt: { text: SkillInvocation.format(input.skill, input.text, []) },
            resume: false,
          })
          .pipe(Effect.mapError((error) => failure(error.message)))
        yield* execution.resume(child.id).pipe(
          Effect.onInterrupt(() => execution.interrupt(child.id)),
          Effect.mapError((error) => failure(`fork ${child.id} failed: ${String(error)}`)),
        )
        const messages = yield* store.context(child.id).pipe(Effect.mapError((error) => failure(error.message)))
        const last = messages.findLast((message) => message.type === "assistant")
        if (!last || last.type !== "assistant") return yield* failure(`fork ${child.id} gave no answer`)
        if (last.error) return yield* failure(`fork ${child.id} failed: ${last.error.message}`)
        return {
          sessionID: child.id,
          text: last.content.flatMap((part) => (part.type === "text" ? [part.text] : [])).join("\n").trim(),
        }
      }),
    })
  }),
)

export const node = makeGlobalNode({
  name: "skill/fork-local",
  layer,
  deps: [SkillFork.node, SessionV2.node, SessionStore.node, SessionExecution.node, SkillScope.node],
})
