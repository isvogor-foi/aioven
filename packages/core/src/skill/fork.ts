export * as SkillFork from "./fork"

import { Context, Effect, Layer, Schema, Scope } from "effect"
import { makeGlobalNode } from "../effect/app-node"
import type { SkillScope } from "./scope"
import type { SessionSchema } from "../session/schema"
import type { SkillV2 } from "../skill"

/**
 * Runs a prepared `context: fork` skill in a child Session. A late-bound port: Location-scoped callers
 * depend on this global node (no SessionV2 type cycle), and the app's `SkillForkLocal` registers the
 * implementation when it builds. Without it, forks fail with a clear error.
 */
export class ForkError extends Schema.TaggedErrorClass<ForkError>()("SkillFork.ForkError", {
  skill: Schema.String,
  message: Schema.String,
}) {}

export type Forked = {
  readonly sessionID: SessionSchema.ID
  /** the child's final answer */
  readonly text: string
}

export interface Interface {
  /** Foreground: waits for the child; interrupting the caller interrupts the child; a crash fails, never retries. */
  readonly run: (input: {
    readonly parentID: SessionSchema.ID
    readonly skill: SkillV2.Info
    /** the prepared skill body, sent as the child's only prompt (no parent history) */
    readonly text: string
    readonly rules: SkillScope.Grant
    readonly agent?: string
  }) => Effect.Effect<Forked, ForkError>
}

export interface Registry extends Interface {
  /** install the runtime for as long as the caller's scope lives */
  readonly register: (runtime: Interface) => Effect.Effect<void, never, Scope.Scope>
}

export class Service extends Context.Service<Service, Registry>()("@opencode/v2/SkillFork") {}

const layer = Layer.sync(Service, () => {
  const installed: { runtime?: Interface } = {}
  return Service.of({
    run: (input) =>
      installed.runtime
        ? installed.runtime.run(input)
        : Effect.fail(new ForkError({ skill: input.skill.name, message: "forked skills need the V2 session runtime" })),
    register: (runtime) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          installed.runtime = runtime
        }),
        () =>
          Effect.sync(() => {
            if (installed.runtime === runtime) installed.runtime = undefined
          }),
      ),
  })
})

export const node = makeGlobalNode({ service: Service, layer, deps: [] })
