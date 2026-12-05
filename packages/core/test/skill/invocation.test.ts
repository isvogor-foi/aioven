import { describe, expect, test } from "bun:test"
import { SkillInvocation } from "@opencode-ai/core/skill/invocation"

const context = { args: "", sessionID: "ses_1", projectDir: "/repo" }
const skill = (content: string, args?: string[]) => ({ content, location: "/skills/fix/SKILL.md", arguments: args })

describe("SkillInvocation", () => {
  test("substitutes arguments with Claude Code semantics", () => {
    const args = { ...context, args: '"hello world" second' }
    expect(SkillInvocation.render(skill("$0|$1|$ARGUMENTS[1]|$2|$ARGUMENTS"), args)).toBe(
      'hello world|second|second|$2|"hello world" second',
    )
    expect(SkillInvocation.render(skill("fix $issue in $file", ["issue", "file"]), { ...context, args: "42" })).toBe(
      "fix 42 in ",
    )
    expect(SkillInvocation.render(skill("costs \\$1.00 at $HOME"), args)).toBe(
      'costs $1.00 at $HOME\n\nARGUMENTS: "hello world" second',
    )
    expect(SkillInvocation.render(skill("${CLAUDE_SKILL_DIR} ${CLAUDE_PROJECT_DIR} ${CLAUDE_SESSION_ID}"), context)).toBe(
      "/skills/fix /repo ses_1",
    )
  })

  test("finds and injects inline and fenced commands once", () => {
    const body = "Status: !`git status`\nKEY=!`literal`\n```!\nls\n```"
    expect(SkillInvocation.commands(body)).toEqual(["ls", "git status"])
    expect(SkillInvocation.inject(body, new Map([["git status", "clean !`x`"], ["ls", "a b"]]))).toBe(
      "Status: clean !`x`\nKEY=!`literal`\na b",
    )
  })

  test("maps allowed tools to allow grants and disallowed tools to restrictions", () => {
    expect(
      SkillInvocation.rules(
        { allowedTools: ['Bash("${CLAUDE_SKILL_DIR}/run.sh" *)', "Write", "mcp__github__*"], disallowedTools: ["Bash(git push *)"] },
        { CLAUDE_SKILL_DIR: "/skills/fix" },
      ),
    ).toEqual({
      allow: [
        { action: "bash", resource: "/skills/fix/run.sh *", effect: "allow" },
        { action: "edit", resource: "*", effect: "allow" },
        { action: "mcp__github__*", resource: "*", effect: "allow" },
      ],
      restrict: [{ action: "bash", resource: "*", effect: "deny" }],
    })
  })
})
