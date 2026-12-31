# Handover of "Fix doors in all missions", 2026-12-31

Base: `d072ae32` on `main`. There is no git bundle, because every commit of this thread is on `main` already. Everything else is in the two
patches. Nobody works on it on the PC any more. The same changes are still uncommitted in `C:\Users\PC\Projects\Rust4GW`.

    git apply --index 1-code-and-missions.patch     # 22 files: code, bot, mission files, docs
    git apply --index 2-world-db.patch              # only if world/world.db is still that of d072ae32, see below

## Done and on main (d072ae32)

The door fixes in gw-engine for Danny's two reports: the wrong door in Minister Cho's Estate, and the walk back at the last door of Vizunah
Square. All checks passed before the rebase onto 3074858e. After the rebase they have not run again.

## In the patches

| Part | State |
|---|---|
| gw-sim: `If::Clear`, `If::TalkedTo`, `Do::Run`, `Do::Wake`, `Foe::heeds_nobody`, names of NPCs, four tests in `tests/goals.rs` | Builds in release. The four tests were never compiled or run |
| gw-simulate: `people`, `recorded` in teams, `model` of allies, `within`, `heeds_nobody` and `patrol` of foes, the needs `clear` and `talked_to`, the deeds `run` and `wake` | Builds in release and was used for the runs below. Its new tests were never compiled or run |
| `world/missions/minister_chos_estate.json` | Won in 36 of 40 runs in hard mode, 11:13 to 13:01, in the middle 11:59. Lost: Yijo Tahn died twice, Master Togo once, the whole party once |
| `world/missions/vizunah_square.json`: the end as in the recording of 14:30, new `sources` | 8 of 12 runs won, 21:48 to 23:25, in the middle 22:44. With the guessed end and the old engine it was 41 of 60 |
| Bot of Minister Cho's Estate: `hold` at the tree until Master Togo is there | Used in the 40 runs. Before it, 11 of 40 runs stood still there. Not tried in the game |
| gw-engine: `WalkMap::cell_to_go_to`, for places with several levels above each other, used in `walker.rs` and `walker/sweep.rs`. Test `a_point_on_two_levels_is_on_the_one_to_which_a_way_leads` in `tests/missions.rs` | **Never compiled.** The runs above are without it |
| `apps/mcp/src/mission_ways.rs`: points of mission goals have to be reached as the walker does it | **Never compiled.** It may find more bots with such a point |
| `docs/missions.md`, `docs/decisions.md` 1016 to 1018 | Written. The table of missions still lacks a row for Minister Cho's Estate and has the old numbers of Vizunah Square |
| `world/world.db` | Both recordings added with `mcp world ... --save`: Minister Cho's Estate 70 foes in 21 groups, Vizunah Square 256 in 24, each from 2 visits. No names of players among the NPCs, no new dialogs |

Why `cell_to_go_to`: in Grand Court of Sebelkeh (map 435, ground 217420) the rifts at (-844, 4870) and (3560, 4874) are on plane 1, with plane 0
under them, to which no way leads. `go_to_first` in `walker/sweep.rs` took the first level, so the last goal of that bot would have waited for a gate.
The wiki names no doors in that mission.

## Left

1. Compile and run the tests. Show that the new test in `tests/missions.rs` fails with `nearest_walkable(to, None, NEAR)` in `go_to_first`.
2. All checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
3. `world/world.db`: "Build bot for Raisu Palace" pushes its file first, and "Add Shadow Passage to database" changes it too. Never merge it. Take the
   one on main whole, then add the two recordings again:
   `mcp world "logs/recordings/2026-12-31_14-16-47.594_Minister Cho's Estate_5752.jsonl" "logs/recordings/2026-12-31_14-30-50.645_Vizunah Square_5752.jsonl" --save`.
   The recordings never go into git. The mission file of Minister Cho's Estate only loads with this data, so both belong into one push. Fetch right before it.
4. 60 runs each, in hard mode with the team of the recording: Vizunah Square (before: 41 of 60) and Zen Daijun (before: 135 of 150). Put the numbers and
   those of Minister Cho's Estate into the table of `docs/missions.md`, and into `docs/bots.md` where they are named.
5. A bot in JSON has changed, so the routes of the website have to be made again: `python -X utf8 tools/website/scripts/bot-routes/trace.py` (about 8 minutes),
   then `cd tools/website && npx --no-install vitest run tests/routes.test.ts`.
6. Check that 1016 is still the next free number in `docs/decisions.md`.
7. One build for all threads on Danny's PC, with Raisu Palace in it. `target/release/rust4gw.exe` there is from 12:48 and has none of these fixes. It can only
   be replaced once the game and Rust4GW are closed.
8. Tell Danny: both causes and fixes, the recordings in the database, the simulated runs, the three other missions with doors (Gate of Madness now
   stays at the rifts until the temple gate opens, Gate of Pain and Ruins of Morah were fine), Grand Court of Sebelkeh, and the build. None of the fixes
   has been tried in the game.

A guess that is named in the docs: nobody knows whether Master Togo counts somebody who was at the tree before he came to his door. In the simulation he does not.

`tools/make_cho.py FILE` writes the mission file of Minister Cho's Estate. The other scripts read a recording (`me.py`, `togo.py`, `stops.py`, `ids.py`,
`way.py`, `foes.py`, `allies.py`), a folder of `mcp simulate --events` (`evme.py`) or `world/ground.db` (`ground.py`, `draw.py`, with a path of the PC in it).
