import { expect, test } from "bun:test"
import path from "path"
import { AIOvenMemory } from "../../src/aioven/memory"

test("memory prompt names the folder and includes the index", async () => {
  const id = `test-${Date.now()}`
  expect(await AIOvenMemory.system(id)).toContain("MEMORY.md is empty.")
  await Bun.write(path.join(AIOvenMemory.dir(id), "MEMORY.md"), "- [Tabs](tabs.md) — user prefers tabs\n")
  const prompt = await AIOvenMemory.system(id)
  expect(prompt).toContain(AIOvenMemory.dir(id))
  expect(prompt).toContain("## MEMORY.md\n- [Tabs](tabs.md) — user prefers tabs")
})

test("a long index is cut to 200 lines", async () => {
  const id = `test-long-${Date.now()}`
  await Bun.write(
    path.join(AIOvenMemory.dir(id), "MEMORY.md"),
    Array.from({ length: 250 }, (_, i) => `- line ${i}`).join("\n"),
  )
  const prompt = await AIOvenMemory.system(id)
  expect(prompt).toContain("- line 199")
  expect(prompt).not.toContain("- line 200")
  expect(prompt).toContain("index truncated")
})

test("agents that cannot write get the index without save instructions", async () => {
  const prompt = await AIOvenMemory.system(`test-ro-${Date.now()}`, { write: false })
  expect(prompt).toContain("bake saves new ones")
  expect(prompt).not.toContain("Save a memory")
})
