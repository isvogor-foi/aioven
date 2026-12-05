import { describe, expect, test } from "bun:test"
import { AIOvenHooks } from "../../src/aioven/hooks"
import { tmpdir } from "os"

const unix = process.platform === "win32" ? test.skip : test

describe("AIOvenHooks", () => {
  test("matchers are case-insensitive regexes on the tool name", () => {
    expect(AIOvenHooks.matches(undefined, "bash")).toBe(true)
    expect(AIOvenHooks.matches("*", "edit")).toBe(true)
    expect(AIOvenHooks.matches("Bash|Edit", "bash")).toBe(true)
    expect(AIOvenHooks.matches("Bash|Edit", "edit")).toBe(true)
    expect(AIOvenHooks.matches("Bash", "bash_output")).toBe(false)
  })

  unix("exit 2 returns stderr as feedback; other failures do not block", async () => {
    const result = await AIOvenHooks.run(
      [
        { command: "exit 1" },
        { matcher: "read", command: "echo never >&2; exit 2" },
        { matcher: "bash", command: 'grep -q \'"tool_name":"bash"\' && echo "no rm here" >&2 && exit 2' },
      ],
      { event: "PreToolUse", tool: "bash", directory: tmpdir(), payload: { tool_name: "bash" } },
    )
    expect(result.feedback).toBe("no rm here")
    expect(result.failures).toEqual(["PreToolUse hook `exit 1` exited with 1: "])
    expect(
      (await AIOvenHooks.run([{ command: "true" }], { event: "Stop", directory: tmpdir(), payload: {} })).feedback,
    ).toBeUndefined()
  })
})
