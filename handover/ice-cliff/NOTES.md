# Handover: four fixes after the check of Ice Cliff Chasms (map 499)

Written 2026-12-31, 16:35 on Danny's PC. Danny asked for these fixes at 13:45 UTC: "yeah, please fix :)".
Nothing of this is on `main`. Nothing was committed, so there is no git bundle, only patches.

- Base commit: `a6c9ea9d2b678806ea9f381de2ba94f150ccdeaf`
- `main` at the time of writing: `9180c259`, which has a newer `world/world.db`, `ground.db` and `props.db`
- `changes.patch`: `git diff --binary HEAD` with all new files, fits the base commit only
- `code-only.patch`: the same without `world/world.db`. Checked with `git apply --check`: it also fits `9180c259`

Do not take `world/world.db` from the patch if `main` has a newer one. Make it again from that of `main` (see "What is left").

## What is done

1. **Claws** (`gw-record/src/world/blows.rs`, `blows.sql`, `world.rs`; `gw-simulate/src/weapons.rs`, `lib.rs`).
   The import counted every spell hit that goes by armor as a hit of the weapon, so fighters looked as if they never hit critically.
   Now only the first hit on the target of an attack counts. New measure `plain_damage`: what a normal hit did to spirits and minions,
   as if they had 60 armor. The simulation: 14% critical or more of at least 12 hits means a rank. Without a rank, the foe hits by its
   level as wands do if `plain_damage` is nearer to that, and as if it had rank 0 otherwise. The database gets version 38.
   Measured with a filter in Python before the code was written: with a rank 16 to 83% critical, without one 0 to 12%.
   The wiki has nothing on the strength of claws. It says that wands and staves go by the level.
2. **Very quick skills** such as Onslaught (`world.rs`). They are over before a look can see them, so 28 pairs of foe and skill were never
   counted. Now the messages `skill_started` (60) and `attack_skill_started` (50) count too, and a look up to 2 s later is the same use.
   Reading all recordings again gave 34 more rows in `seen_skill`.
3. **Icy Ground** on map 499: one row in `ground_effect_place`, everything below height 25, no guess. Of 88 stops of 2.5 s or more below
   that height 72 got it, of 368 above none. The other 16 are all around (4300, -3050) at the shore of a lake; the simulation gives it
   there too. Wiki: 70% slower. Recordings: 75%, which the simulation already used.
4. **Mountain Aloes** (`gw-sim/src/world/hidden.rs`, `contagion.rs`): plants come out for 2 s, not 3.5 s, and turn to the party at once.
   Of 10 recorded Aloes 9 began a skill 1.97 to 2.3 s after they were seen, one after 3.2 s. Humans, Wardens, Naga and others stay as
   they were. Seen, not changed: a quarter of the 67 recorded Afflicted also act before 3.1 s, the simulation lets none do so.

## What is tested

- `cargo test -p gw-record --test world`: 95 of 96 passed. The failing one, `heights_are_kept_when_an_older_file_has_none`, was repaired
  and passes on its own. The whole file was not run again after that.
- `cargo test -p gw-sim --test hidden`: all 7 pass, with the new one for plants.
- `cargo test -p gw-simulate --lib weapons`: 20 failed because `world/world.db` was still version 37. The database is version 38 now, but
  they were **not run again**. The new test `creatures_without_a_rank_hit_by_their_level_if_they_hit_hard` has never passed yet.
- **Not run**: `cargo fmt --check`, clippy, the full `cargo test --workspace`, and any simulation with the changes.
- Reading all recordings again with the old program gave the same database apart from the order, except that it loses 3 rows of `seen_run`
  and their drops. `scripts/after_again.py` puts them back.

## Measurements so far

`measurements/before.txt`: the program of the base commit, 22 maps, 6 runs each, seeds from 20: **85.5%** on average, Ice Cliff Chasms 87.2%
in this set and 89.0% in an earlier one with 12 runs. The average varies by about 0.7 points by dice, single maps by 5 and more.
`measurements/before/` has the numbers of each run, `icy.json` and `icyyes.pkl` those about Icy Ground. There is nothing for "after" yet.
An earlier trial with forced ranks for claws, Onslaught and Icy Ground on the lakes gave 92.2% for Ice Cliff Chasms. It is not this code.

## What is left

1. Fetch `main`, apply `code-only.patch`, build `mcp` (`cargo build --release --bin mcp`).
2. Make `world/world.db` again: put the recordings into `logs/recordings/` of a home folder that has the `world/` of `main`, run
   `mcp world --again --save`, then `python after_again.py OLD_WORLD.db NEW_WORLD.db` (3 runs and the row for Icy Ground).
   `scripts/visits.py` tells which recordings the database knows and copies only those. It needs all in the project files under
   `recordings/` from 2026-12-23 to 26, also `Varajar Fells`, without the few it lists as "never in the database", and the one of
   Ice Cliff Chasms (`2026-12-31_09-07-50.862`). `main` also has a visit of Shadow's Passage (map 232), whose recording I do not have.
   If one is missing, `--again` changes nothing and says so. Compare with `scripts/dbdiff.py`.
3. Run the tests above, then format, clippy and `cargo test --workspace`.
4. Simulate the same 22 maps with `scripts/w/runall.py HOME OUT --runs 6` and compare with `before.txt`. If a map gets clearly worse, find
   out why before the push. The scripts have paths of Danny's PC in them.
5. Add rows for the four rules to `docs/decisions.md` with the next free numbers, and change numbers in the README if they changed.
6. Commit to `main` (no branch, no pull request), push, build on Danny's PC when it is on, and tell Danny in plain words what is in it,
   that the wiki has nothing on claws, and where wiki and recordings disagree (Icy Ground 70 and 75%).

Causes still unknown, not promised to Danny: Mountain Pinesouls live 9 s in the recording and 15 s in the simulation, and Ice Imps attack
twice as often as in the simulation.

Left out on purpose: recordings, built programs, saved wiki pages.
