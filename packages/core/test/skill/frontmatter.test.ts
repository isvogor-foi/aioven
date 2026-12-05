import { describe, expect, test } from "bun:test"
import { SkillFrontmatter } from "@opencode-ai/core/skill/frontmatter"

describe("SkillFrontmatter", () => {
  test("reads Claude Code fields into camelCase, ignoring unknown and malformed ones", () => {
    expect(
      SkillFrontmatter.parse({
        name: "review",
        "argument-hint": "[branch]",
        arguments: "base head",
        "disable-model-invocation": "yes",
        "user-invocable": false,
        "allowed-tools": "Bash(git diff *), Read Grep",
        "disallowed-tools": ["Edit", "Write"],
        context: "fork",
        background: "off",
        tier: "small",
        budget: 50000,
        "requires-tools": "webfetch",
        unknown: 1,
        model: "",
      }),
    ).toEqual({
      argumentHint: "[branch]",
      arguments: ["base", "head"],
      modelInvocable: false,
      slash: false,
      allowedTools: ["Bash(git diff *)", "Read", "Grep"],
      disallowedTools: ["Edit", "Write"],
      context: "fork",
      background: false,
      tier: "small",
      budget: 50000,
      requiresTools: ["webfetch"],
    })
    expect(SkillFrontmatter.parse({ context: "inline", tier: "huge", budget: -1 })).toEqual({})
  })

  test("V2 slash wins over the user-invocable alias", () => {
    expect(SkillFrontmatter.parse({ slash: true, "user-invocable": false }).slash).toBe(true)
  })

  test("hides skills for other hosts or missing tools", () => {
    expect(
      SkillFrontmatter.incompatible({ compatibility: "Cowork in the Claude desktop app, and Cowork Remote" }),
    ).toBe("needs cowork")
    expect(
      SkillFrontmatter.incompatible({ compatibility: "Claude Code … when the Claude in Chrome extension is connected" }),
    ).toBe("needs claude in chrome")
    expect(SkillFrontmatter.incompatible({ compatibility: "Requires Python 3.11" })).toBeUndefined()
    expect(SkillFrontmatter.incompatible({ requiresTools: ["webfetch", "chrome"] }, new Set(["webfetch"]))).toBe(
      "needs tools: chrome",
    )
    expect(SkillFrontmatter.incompatible({ requiresTools: ["chrome"] })).toBeUndefined()
  })
})
