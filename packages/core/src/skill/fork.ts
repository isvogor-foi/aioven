export * as SkillFork from "./fork"

import { Context, Effect, Schema } from "effect"
import { Node } from "../effect/app-node"
import { LayerNode } from "../effect/layer-node"
import type { PermissionV2 } from "../permission"
import type { SessionSchema } from "../session/schema"
import type { SkillV2 } from "../skill"

/**
 * Runs a prepared `context: fork` skill in a child Session. A port, like SessionExecution: Location-scoped
 * callers reach it at call time, and the app binds the local implementation (`SkillForkLocal`).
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
    readonly rules: PermissionV2.Ruleset
    readonly agent?: string
  }) => Effect.Effect<Forked, ForkError>
}

export class Service extends Context.Service<Service, Interface>()("@opencode/v2/SkillFork") {}

export const node = LayerNode.unbound(Service, Node.tags.values.global)
