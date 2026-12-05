export * as SkillScope from "./scope"

import { Context, Effect, Layer } from "effect"
import { makeGlobalNode } from "../effect/app-node"
import type { PermissionV2 } from "../permission"

/**
 * Permission grants from active skills for one Session, in memory and process-global; they last until the
 * Session's drain ends. Grants never override the agent: a deny from the agent always wins.
 * - `allow` (from `allowed-tools`) only turns an agent "ask" into "allow".
 * - `restrict` (from `disallowed-tools`, and a fork's `skills:` list) is evaluated on its own and can only deny.
 */
export type Grant = {
  readonly allow: PermissionV2.Ruleset
  readonly restrict: PermissionV2.Ruleset
}

export const empty: Grant = { allow: [], restrict: [] }

export interface Interface {
  readonly grant: (sessionID: string, grant: Grant) => Effect.Effect<void>
  readonly get: (sessionID: string) => Effect.Effect<Grant>
  readonly clear: (sessionID: string) => Effect.Effect<void>
}

export class Service extends Context.Service<Service, Interface>()("@opencode/v2/SkillScope") {}

const layer = Layer.sync(Service, () => {
  const scopes = new Map<string, Grant>()
  return Service.of({
    grant: (sessionID, grant) =>
      Effect.sync(() => {
        const current = scopes.get(sessionID) ?? empty
        scopes.set(sessionID, {
          allow: [...current.allow, ...grant.allow],
          restrict: [...current.restrict, ...grant.restrict],
        })
      }),
    get: (sessionID) => Effect.sync(() => scopes.get(sessionID) ?? empty),
    clear: (sessionID) => Effect.sync(() => void scopes.delete(sessionID)),
  })
})

export const node = makeGlobalNode({ service: Service, layer, deps: [] })
