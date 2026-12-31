# Raisu Palace: handover, 2026-12-31, 16:35 on Danny's PC

Danny's request: "I have added a recording for the mission Raisu Palace. Can you build a bot from it and add the data into the database? Also create
a simulation. The NPCs in the beginning are required for build the same path. Keep the door problem in mind. There are alot :D"

Nothing of this is on `main` yet.

## What is here

- `raisu-mission.bundle`: 4 commits on top of **d072ae32** (`origin/main` when this was written). The last one is
  **b99fb1c4a8e85a05a9daf28925d97f3df056de3b**. Get them with `git fetch raisu-mission.bundle main` and `git merge --ff-only FETCH_HEAD`.
- There were no uncommitted changes, so there is no patch.
- `helpers/`: small scripts, not for the repository. `dec.py NUMBER` writes the 15 decisions again, beginning with that number, at the end of
  `docs/decisions.md` (if `main` has new decisions by then: take the file of `main`, then run it). `sum.py FILE` sums up the output of
  `simulate`. `sim.sh` and `try.sh` have paths of this PC in them.

| Commit | What |
|---|---|
| f032d12a | `world/world.db` with Raisu Palace (22 doors, NPCs, four acid traps, foes), traps that go on and off, patrols apart from foes they only met |
| 58a827be | A goal of a mission can name foes that are attacked `first` |
| 74eae516 | Simulated game: allies who are asked to come along, portals that send foes again and again, allies who fight as recorded |
| b99fb1c4 | The bot `bots/missions/factions/raisu_palace.json`, the simulation `world/missions/raisu_palace.json`, campaign steps, documents, decisions 1016 to 1030, website routes |

## What is tested

- On b456cc14, before the last rebases: `cargo fmt --check`, clippy and `cargo test --workspace` all passed.
- On f8274a49: the mission tests of gw-simulate, and all of gw-json and gw-record passed, except
  `a_question_about_a_skill_tells_what_it_does_and_against_whom`. It failed with "interrupted", which is the time limit for questions to the
  database, while other builds kept the PC busy. By itself it passed.
- On d072ae32 (with the door fixes): the release build works, and the bot won 86 of 100 simulated runs in hard mode, median 13:28. That is the same
  as before the door fixes, to the second.

## What is not tested

- **Clippy and the tests on top of d072ae32.** They stopped because a new test in `crates/gw-engine/tests/missions.rs` (from d072ae32) has a
  `Do::Walk` without the new field `wanders`. I added `wanders: false` to it in 74eae516. After that,
  `cargo fmt --check` and `cargo test -p gw-engine --test missions` passed (14 tests). Nothing else was run after it.
- Normal mode on top of d072ae32. Before it, 60 of 60 runs were won, median 10:55. The documents say so.
- The bot has not been tried in the game.

## What is left

1. `git fetch`, and rebase if `main` has moved. `world/world.db` cannot be merged. The coordinator arranged that this work pushes that file first, and
   that "Fix bot at doors in missions" adds maps 214 and 215 to it afterwards. If somebody else has pushed it before: take theirs, and add the two
   recordings of Raisu Palace again with `world FILES --save` (they are of 2026-12-31, 10:30 and 11:01, and are not in git).
2. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
3. Work out the website's routes again: `python tools/website/scripts/bot-routes/trace.py` (needs a release build, takes several minutes). The entry of
   `raisu_palace` in `ways.json` was made before 3074858e changed `apps/mcp/src/ways.rs`. Then `npx vitest run tests/routes.test.ts` in
   `tools/website`.
4. If wanted, 60 runs in normal mode again: `mcp simulate "Raisu Palace" --runs 60 --normal --team RECORDING`. The team comes from the recording of
   11:01, which is not included here.
5. Push to `main`, and tell the coordinator the commit. "Fix bot at doors in missions" does the one build in the Rust4GW folder for everybody.
6. Tell Danny the result, with the points below.

## What Danny should be told

- 86 of 100 simulated runs won in hard mode, about 13:28 (the recording took 12:04). Nearly all lost runs are lost in the first three minutes or so, before
  Talon Silverwing has closed the first gates, because Master Togo or Mhenlo dies. Not yet tried in the game.
- The bot takes Talon Silverwing and Danika along and goes the way of the recording. Other pairs need another way.
- Where the wiki and the recording disagree:
  - Acid traps: 20 damage each second in the wiki, 15 in the recording, and only for about 4 of 8 seconds. The wiki says the carpet is safe, but in
    the recording the traps go across it too. The simulation uses the values of the recording.
  - Danika has Healing Breeze in this mission by the wiki, but never used it in 12 minutes. Talon never used Tiger Stance. Nika used "Return", which
    the wiki does not list.
- Guesses, because only Talon and Danika were recorded through the whole mission: where the parts of Argo, Nika, Cynn and Panaku begin.
- Not simulated: the skill that Kuunavang offers.
