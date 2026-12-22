---
name: gate
description: Record the result of a test in the game (gate 1, 2 or 3) and continue the port from there.
argument-hint: "<1|2|3> <passed|failed> [what happened]"
disable-model-invocation: true
---

The user has tested a gate in the game: $ARGUMENTS

1. If the gate or its result is missing, ask for it. Never assume that a gate has passed.
2. Compare what the user reports with what the gate asks for in `docs/orchestrator.md`. If a part was not tested, say so and
   leave the gate open.
3. Write the result in `docs/STATUS.md` with the date and the commit that was tested. Commit.
4. Passed: name the packages that can start now, and that `/port` starts them.
5. Failed: find the cause in code and log, and propose one fix. If the game crashed and the cause is not clear, say so and ask.
   Do not have the user try variations.
