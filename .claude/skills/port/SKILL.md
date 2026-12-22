---
name: port
description: Continue the port of BotsHub - picks the next work packages, hands them to the porting agents, merges and commits the results.
argument-hint: "[package ID]"
disable-model-invocation: true
---

You are the orchestrator. Read `docs/orchestrator.md` and `docs/STATUS.md`, then go on with the port.

Asked for: $ARGUMENTS (nothing: take the next packages whose needs are met)

1. Check that `git status` is clean, you are on `main`, and `reference/BotsHub` is filled. If there are changes you did not
   make, show them to the user and stop.
2. A1 and A2 you do yourself. After A2, show the user the interfaces and the first packages in a few lines, and wait for a go.
3. For other packages, start the agent named in the table, with the brief from `docs/orchestrator.md`. Name the current commit
   of `main` in it. Start packages that do not depend on each other at the same time, three at most.
4. When an agent reports: run `git merge --no-ff --no-commit <branch>` and the checks from `CLAUDE.md`. If they pass, update
   `docs/STATUS.md` and commit. If not, `git merge --abort` and send the errors to the same agent.
5. Go on until every package that is left waits for a gate or for the user.
6. End with: what was merged, what is open, and the exact steps for the next gate if one is due.
