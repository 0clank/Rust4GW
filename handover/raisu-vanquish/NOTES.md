# Raisu Palace (explorable area): handover, 2026-12-31 16:35 local time

Danny's request: "I have added a recording for the non mission Raisu Palace. Can you add that into the database and fix the
vanquish there? It runs into a portal before finishing."

## State

- Only looked at things so far. **No file of the repository was changed**, so there is no patch here. Nothing was committed or pushed.
- Looked at on commit `d072ae32` (`main`, the same as `origin/main` at 16:28). The Rust4GW folder has uncommitted changes of the
  thread "Fix bot at doors in missions", among them `world/world.db` and `walker/sweep.rs`. They are not part of this work.
- Not started: the wiki, the database, the fix, the simulation.

## Recordings (in `logs/recordings`, not in git)

| File begins with | Map | Result |
|---|---|---|
| `2026-12-31_16-03-38.285` | 233 Raisu Palace Explorable, hard mode | the one of the request. 129 foes killed, 24 left, 35% of the map seen, then came to map 225 (Raisu Palace Mission, as outpost) |
| `2026-12-31_15-48-21.248` | 269 Tahnakai Temple Explorable, hard mode | 0 killed, 37 left, 38% seen, then came to map 217 (Tahnakai Temple). Danny has not asked for a fix there |

Both were made with "Auto Vanquish and Explore" (one action, `sweep` with `whole_map`) and are complete, with an `end` line.
`target/release/rust4gw.exe` is from 12:48 that day, so it is older than `d072ae32` (16:04). I took it for the program that ran, the
recordings do not say so.

The ground as read in the game is in `logs/ground/233 Raisu Palace Explorable.json` and `logs/ground/269 Tahnakai Temple Explorable.json`,
also only on the PC.

## Found: the exit it walks through is not among the exits the bot knows

The bot keeps away from every exit it knows. In both runs the map changed far away from all of them:

| | Raisu Palace (233) | Tahnakai Temple (269) |
|---|---|---|
| Player (agent) | 45 | 47 |
| Last recorded place | (-16345, -4696) at t=1325138 | (-7070, -7864) at t=385048 |
| Map left at about (new map's `t` minus its `since`) | t=1327482 | t=388184 |
| Nearest known exit | (-21526, -4667), 5181 away | (-11144, -15027), 8241 away |
| Exits the bot said it keeps away from | 9 | 4 |

- After its last recorded place the player had 2 to 3 seconds left, far too little for those distances. The speed was not worked out.
- Last goal in Raisu Palace: "Everything around was seen: going to -14898, -5296, a way of 3160" at t=1310645. After that the player went
  on west along y = -4700.
- Last goal in Tahnakai Temple: "going to -6060, -8476, a way of 8800" at t=367201. The player went south along x = -7070.

Known exits of 233, from the ground file: (24231,-328) (23277,-11316) (28146,-9798) (-28181,-10338) (-30653,-7767) (-26115,-7316)
(-21526,-4667) (-26023,-4631) (-8309,-14965). Map 225 has the same nine.
Known exits of 269: (2731,-15993) (11761,-19938) (-11144,-15027) (2317,-17485). Map 217 has the same four.

**Ruled out:** decision 1001 (portals are no exits on the map of a mission, `is_mission` in `crates/gw-engine/src/pathing/mod.rs`). It would
empty the list, but both recordings have the line "Walkable ground: ... away from 9 exits" (4 in Tahnakai Temple).

**Not known:** why the exit is missing. It may be a place that is not a portal in the map file, or the area that takes the player away
reaches much further than the point in the list. Both are guesses.

## Where to go on

- Exits are read in `crates/gw-record/src/landscape/map_file.rs:204` (`fn exits`) and used in `crates/gw-engine/src/pathing/grid.rs`
  (`exits`, `cells_behind_exits`), `walker.rs:1054` (`leads_past_exit`) and `walker/sweep.rs`. Connections between maps with places are in
  `crates/gw-data/src/connections.rs`.
- Map 233 and the mission 225 have the same exits, but foes and data have to stay apart. The mission belongs to "Build bot for Raisu Palace".
- The foes that were left (24) were not looked at: neither where they are, nor whether they are behind this exit.
- wiki.guildwars.com refused page fetches in an earlier thread. A web search limited to it and guildwars.fandom.com worked.

## Rules given for this work

- From the project instructions: commit directly to `main`, no branches or pull requests. Check the wiki before assuming anything about
  the game.
- From the coordinator: do not build in the Rust4GW folder. Leave `world/ground.db` and `world/props.db` alone. `world/world.db` cannot be
  merged, so take the newest one from `main` right before the push and add the data again.
