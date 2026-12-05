export * as ConfigAIOven from "./aioven"

import { Schema } from "effect"
import { PositiveInt } from "../schema"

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
}).annotate({ description: "AIOven harness settings: model tiers, terse mode and per-agent budgets" })
export type Info = Schema.Schema.Type<typeof Info>
