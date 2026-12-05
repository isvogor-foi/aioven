export * as SkillScope from "./scope"

import { Context, Effect, Layer } from "effect"
import { makeGlobalNode } from "../effect/app-node"
import type { PermissionV2 } from "../permission"

/**
 * Permission rules granted by inline skills (`allowed-tools`, `disallowed-tools`) for one Session.
 * In memory and process-global: rules last until the Session's drain ends with no pending input.
 * PermissionV2 and tool materialization layer them over the agent's rules.
 */
export interface Interface {
  readonly grant: (sessionID: string, rules: PermissionV2.Ruleset) => Effect.Effect<void>
  readonly rules: (sessionID: string) => Effect.Effect<PermissionV2.Ruleset>
  readonly clear: (sessionID: string) => Effect.Effect<void>
}

export class Service extends Context.Service<Service, Interface>()("@opencode/v2/SkillScope") {}

const layer = Layer.sync(Service, () => {
  const scopes = new Map<string, PermissionV2.Ruleset>()
  return Service.of({
    grant: (sessionID, rules) =>
      Effect.sync(() => {
        if (rules.length > 0) scopes.set(sessionID, [...(scopes.get(sessionID) ?? []), ...rules])
      }),
    rules: (sessionID) => Effect.sync(() => scopes.get(sessionID) ?? []),
    clear: (sessionID) => Effect.sync(() => void scopes.delete(sessionID)),
  })
})

export const node = makeGlobalNode({ service: Service, layer, deps: [] })
