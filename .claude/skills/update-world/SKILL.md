---
name: update-world
description: Bring new recordings into the files about maps, foes and NPCs in world/, check what they tell, and commit them. Use after recorded runs, when the user says that they recorded something, or before a map or foe is simulated.
argument-hint: "[map or bot]"
---

Update `world/` from the recordings: $ARGUMENTS

Never start the game. Never read the files in `world/` or `logs/recordings` whole: they are long. Ask with the tools below.

1. **Find out where the recordings are.** They are in `logs/recordings` on the PC of the user and are never in git, because they show
   who plays. If that folder is missing here, say so and stop: this has to run on that PC.
2. **Add them.** The window does this after each run, but older or missed ones are added with:

   ```bash
   cargo run --release -q -p mcp -- world
   ```

   Has the reading of recordings changed since they were added (`crates/gw-record/src/world.rs`)? Then use `world --again`. It works
   out everything anew, keeps what is under `known`, and changes nothing if a recording is gone.
3. **Look at the result**, only for what was recorded:

   ```bash
   cargo run --release -q -p mcp -- facts                          # overview
   cargo run --release -q -p mcp -- facts --map Wajjun --hard      # groups, places, patrols, one line for each foe
   cargo run --release -q -p mcp -- facts --foe "Mantid Drone"     # all numbers and skills of a foe
   cargo run --release -q -p mcp -- facts --npc merchant           # places, dialogs, wares and prices of NPCs
   cargo run --release -q -p mcp -- facts --gear vampiric          # what a mod, rune, weapon or armor gives
   cargo run --release -q -p mcp -- facts --skill "shadow form"     # what a skill costs and does
   cargo run --release -q -p mcp -- facts --against burning        # the skills that are strong against something
   ```

   With the MCP server, `world_facts` does the same, and `run_overview` and `run_detail` show a single run.
4. **Check it.** Look for `MISSING`, for `IS NOT WHAT THE WIKI SAYS`, for foes without a name, and for values that cannot be right:
   patrols faster than 250, groups of only a part of a visit, health that is not the one of the level.
   A measured number wins over the wiki. Never correct a measured number by hand: find the mistake in the recorder and fix it with a test.
5. **Name foes.** A foe without a name is `model 1234`. Only if it is certain which one it is, enter its `model` under `known` in
   its file, such as `world/foes/Mantid Drone/level 17.json`, rename the file to the model, and say from what you know it. Do not guess. Then run step 2 with `--again`.
6. **Commit** the changed files in `world/` by name, for example `world: three runs of Mantids in hard mode`. Check in the diff that
   no name of a player is in it, also not in the texts of dialogs in `world/npcs`.
7. **Report** in a few sentences: what is new, what does not fit, what is still missing and which run would show it.
