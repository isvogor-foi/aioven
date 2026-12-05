import { describe, expect, test } from "bun:test"
import path from "path"
import { mkdtemp, mkdir } from "fs/promises"
import { tmpdir } from "os"
import { ClaudeSettings } from "../../src/aioven/claude-settings"

describe("ClaudeSettings", () => {
  test("maps Claude Code permission rules", () => {
    expect(ClaudeSettings.rule("Bash(npm test:*)", "allow")).toEqual([
      { permission: "bash", pattern: "npm test *", action: "allow" },
    ])
    expect(ClaudeSettings.rule("Bash(git push)", "deny")).toEqual([
      { permission: "bash", pattern: "git push", action: "deny" },
    ])
    expect(ClaudeSettings.rule("Edit(./src/**)", "ask")).toEqual([
      { permission: "edit", pattern: "src/**", action: "ask" },
    ])
    expect(ClaudeSettings.rule("Read", "allow")).toEqual([{ permission: "read", pattern: "*", action: "allow" }])
    expect(ClaudeSettings.rule("mcp__github__search", "allow")).toEqual([
      { permission: "github_search", pattern: "*", action: "allow" },
    ])
    expect(ClaudeSettings.rule("mcp__github", "deny")).toEqual([
      { permission: "github_*", pattern: "*", action: "deny" },
    ])
    expect(ClaudeSettings.rule("WebFetch(domain:example.com)", "allow")).toEqual([])
    expect(ClaudeSettings.rule("Unknown(x)", "allow")).toEqual([])
  })

  test("a plain action stays as the fallback when patterns are merged in", () => {
    expect(
      ClaudeSettings.mergePermission({ bash: "ask", edit: { "*": "allow" } }, { bash: { "rm *": "deny" } }),
    ).toEqual({
      bash: { "*": "ask", "rm *": "deny" },
      edit: { "*": "allow" },
    })
  })

  test("loads user, project and local settings; deny wins; command hooks are flattened", async () => {
    const home = await mkdtemp(path.join(tmpdir(), "cs-home-"))
    const worktree = await mkdtemp(path.join(tmpdir(), "cs-proj-"))
    await mkdir(path.join(home, ".claude"))
    await mkdir(path.join(worktree, ".claude"))
    await Bun.write(
      path.join(home, ".claude", "settings.json"),
      JSON.stringify({
        permissions: { allow: ["Bash(rm:*)"] },
        hooks: { PreToolUse: [{ matcher: "Bash", hooks: [{ type: "command", command: "check.sh", timeout: 5 }] }] },
      }),
    )
    await Bun.write(
      path.join(worktree, ".claude", "settings.local.json"),
      JSON.stringify({
        permissions: { deny: ["Bash(rm:*)"] },
        hooks: { Stop: [{ hooks: [{ type: "command", command: "bun test" }, { type: "prompt" }] }] },
      }),
    )
    await Bun.write(path.join(worktree, ".claude", "settings.json"), "not json")

    const result = await ClaudeSettings.load(worktree, home)
    expect(result.permission).toEqual({ bash: { "rm *": "deny" } })
    expect(result.hooks).toEqual({
      PreToolUse: [{ matcher: "Bash", command: "check.sh", timeout: 5 }],
      PostToolUse: [],
      Stop: [{ matcher: undefined, command: "bun test", timeout: undefined }],
    })
  })
})
