export * as Skill from "./skill"

import { Schema } from "effect"
import { optional } from "./schema"
import { AbsolutePath } from "./schema"

export interface DirectorySource extends Schema.Schema.Type<typeof DirectorySource> {}
export const DirectorySource = Schema.Struct({
  type: Schema.Literal("directory"),
  path: AbsolutePath,
}).annotate({ identifier: "SkillV2.DirectorySource" })

export interface UrlSource extends Schema.Schema.Type<typeof UrlSource> {}
export const UrlSource = Schema.Struct({
  type: Schema.Literal("url"),
  url: Schema.String,
}).annotate({ identifier: "SkillV2.UrlSource" })

export const Tier = Schema.Literals(["small", "medium", "large"])
export type Tier = typeof Tier.Type

// Frontmatter shared with Claude Code (kebab-case in SKILL.md, camelCase here). AIOven extensions: tier, budget, requiresTools.
export const Meta = {
  whenToUse: Schema.String.pipe(optional),
  argumentHint: Schema.String.pipe(optional),
  arguments: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
  /** false: listed in the slash menu only, never to the model (CC `disable-model-invocation: true`) */
  modelInvocable: Schema.Boolean.pipe(optional),
  allowedTools: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
  disallowedTools: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
  model: Schema.String.pipe(optional),
  effort: Schema.String.pipe(optional),
  context: Schema.Literal("fork").pipe(optional),
  agent: Schema.String.pipe(optional),
  background: Schema.Boolean.pipe(optional),
  paths: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
  compatibility: Schema.String.pipe(optional),
  /** skills a forked run may invoke */
  skills: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
  tier: Tier.pipe(optional),
  budget: Schema.Number.pipe(optional),
  requiresTools: Schema.mutable(Schema.Array(Schema.String)).pipe(optional),
}

export interface Info extends Schema.Schema.Type<typeof Info> {}
export const Info = Schema.Struct({
  name: Schema.String,
  description: Schema.String.pipe(optional),
  /** shown in the slash menu; CC `user-invocable` is read as an alias */
  slash: Schema.Boolean.pipe(optional),
  location: AbsolutePath,
  content: Schema.String,
  ...Meta,
}).annotate({ identifier: "SkillV2.Info" })

export interface EmbeddedSource extends Schema.Schema.Type<typeof EmbeddedSource> {}
export const EmbeddedSource = Schema.Struct({
  type: Schema.Literal("embedded"),
  skill: Schema.suspend(() => Info),
}).annotate({ identifier: "SkillV2.EmbeddedSource" })

export type Source = DirectorySource | UrlSource | EmbeddedSource
export const Source = Object.assign(
  Schema.Union([DirectorySource, UrlSource, EmbeddedSource]).pipe(
    Schema.toTaggedUnion("type"),
    Schema.annotate({ identifier: "SkillV2.Source" }),
  ),
  {
    equals: (a: Source, b: Source) => {
      if (a.type !== b.type) return false
      if (a.type === "directory" && b.type === "directory") return a.path === b.path
      if (a.type === "url" && b.type === "url") return a.url === b.url
      if (a.type === "embedded" && b.type === "embedded") return a.skill.name === b.skill.name
      return false
    },
    key: (source: Source) =>
      source.type === "directory"
        ? `directory:${source.path}`
        : source.type === "url"
          ? `url:${source.url}`
          : `embedded:${source.skill.name}`,
  },
)
