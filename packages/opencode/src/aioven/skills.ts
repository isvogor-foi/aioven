export * as AIOvenSkills from "./skills"

/** Location of bundled skills (upstream's convention); a skill file on disk with the same name replaces one. */
export const LOCATION = "<built-in>"

/** Skills shipped with AIOven. Plain text so they need no file loader; registered before disk discovery. */
export const SKILLS = [
  {
    name: "code-review",
    description:
      "Review a change (uncommitted diff, a commit range or a PR) for bugs and report findings ranked by severity. Use when asked to review code, check a diff or look for bugs before merging.",
    content: `# Code review

1. Find the change. Default: \`git diff HEAD\` plus untracked files (\`git status --porcelain\`). If the user names a commit, branch or PR, diff against that (\`git diff main...HEAD\`, \`gh pr diff <n>\`).
2. Read every changed hunk, and enough surrounding code to know what it calls and what calls it. Read the tests that cover it.
3. Hunt for defects, in this order:
   - correctness: wrong logic, off-by-one, null/undefined, unhandled errors, races, broken invariants;
   - security: injection, secrets, unsafe input, missing auth checks;
   - contracts: changed signatures or behaviour that callers still assume;
   - tests: new behaviour without a test, tests that cannot fail;
   - project rules (AGENTS.md, CLAUDE.md, rules files) the diff breaks.
4. Verify each candidate before reporting it: point at the exact line and describe the input that makes it fail. Drop anything you cannot ground in the code.
5. Report findings most severe first:

   **[critical|major|minor|nit] path:line — one-line claim**
   Failure: concrete input or state → wrong result.
   Fix: the smallest change that fixes it.

End with one line: the count per severity and whether the change is safe to merge. Do not edit files unless asked to fix the findings.`,
  },
  {
    name: "debug",
    description:
      "Find the root cause of a bug, failing test or crash with a reproduce → hypothesise → test loop, then fix it with a regression test. Use when something is broken and the cause is unknown.",
    content: `# Debug

Work the loop; never guess a fix before the cause is shown.

1. **Reproduce.** Get one command that shows the failure (a failing test, a script, a curl). Record its exact output. If it does not reproduce, say so and gather more facts (logs, versions, inputs) before going on.
2. **Narrow.** Read the stack trace and the code it names. Bisect: inputs (smallest failing input), code (\`git bisect\` when it used to work), or layers (add a temporary log at each boundary).
3. **Hypothesise.** Write down one specific cause that explains all the evidence so far.
4. **Test the hypothesis** with the cheapest experiment that could prove it wrong. If it is wrong, cross it off and go back to 2. Keep a short list of what has been ruled out.
5. **Fix the cause**, not the symptom. Add a regression test that fails before the fix and passes after.
6. **Verify.** Re-run the reproduction and the related test suite. Remove temporary logs.

Report: the root cause in one sentence, the evidence that proved it, the fix, and the test that guards it.`,
  },
  {
    name: "batch",
    description:
      "Apply the same change across many files or modules by fanning out to parallel subagents, then verify. Use for repetitive edits like migrations, renames, adding a field everywhere or fixing one lint rule across a codebase.",
    content: `# Batch

1. **Scope.** List every target with a search (grep, glob, ast_grep). Show the count. If it is under 5 files, do it yourself; stop here.
2. **Recipe.** Do the change by hand on one representative target. Turn it into exact instructions: what to change, what to leave alone, how to verify one target.
3. **Split** the targets into independent groups of about 3–10 files, so no two groups touch the same file.
4. **Fan out.** Start one task (subagent) per group in a single message so they run in parallel. Give each: the recipe, its file list, and "report changed files and anything you could not do". Run at most 6 at once.
5. **Collect.** Merge the reports. Re-run the search from step 1 to find missed targets, and handle them.
6. **Verify** once for everything: typecheck, tests, lint. Fix failures (or hand them back to a subagent with the error).

Report: targets changed, targets skipped and why, and the verification results.`,
  },
  {
    name: "ship",
    description:
      "Commit the work, push a branch, open a pull request and watch CI until it is green, fixing failures. Use when the user asks to ship, open a PR, or get a change merged-ready.",
    // pushes and opens PRs: only when the user runs /ship
    modelInvocable: false,
    content: `# Ship

Never merge, force-push or push to the default branch. Ask before anything else irreversible.

1. **Check.** \`git status\`, \`git diff\`. Run the project's typecheck and tests (see AGENTS.md / package scripts). Fix failures first.
2. **Branch.** If on the default branch, create a short branch named after the change (follow AGENTS.md naming rules).
3. **Commit.** Stage only files that belong to the change; never secrets (.env, credentials). Write the message in the repo's convention (conventional commits if used: \`type(scope): summary\`).
4. **Push** with \`git push -u origin HEAD\`.
5. **Pull request.** If none exists (\`gh pr view\`), create one: \`gh pr create --title … --body …\`. Body: what changed, why, how it was tested.
6. **Watch CI** with \`gh pr checks --watch\`. On a failure: read the log (\`gh run view <id> --log-failed\`), fix the cause, commit, push, watch again. Stop after 3 rounds and report.
7. **Review comments** (\`gh pr view --comments\`): fix what is clearly right, answer the rest, push.

Report the PR URL and the final check status.`,
  },
] as const
