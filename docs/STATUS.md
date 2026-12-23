# Status

Kept up to date by the orchestrator. Packages are described in `orchestrator.md`.

| Package | State | Branch | Waits for |
|---|---|---|---|
| A1 Workspace | merged | `main` | |
| A2 Shared interfaces | merged | `main` | |
| B1 Pattern scanner | merged | `main` | |
| B2 Injected code and queue | merged | `main` | |
| B3 ID tables | merged | `main` | |
| B4 JSON bots: reading | merged | `main` | |
| B5 Simulated game | merged | `main` | |
| B6 Window | merged | `main` | |
| C1 Attach and read | merged | `main` | gate 1 |
| C2 Hook and first commands | merged, not tried in the game | `main` | gate 2 |
| D1 Travel, NPCs, vanquish state | merged, not tried in the game | `main` | gate 3 |
| D2 Moving and fighting | merged | `main` | |
| D3a The seven vanquishes as JSON | merged | `main` | |
| D3b Player for JSON bots | running | | gate 3 |
| E1 Pathfinding | running | | |
| E2 Teams and builds | waiting | | interfaces |
| E3 Items, loot, storage | waiting | | interfaces |
| E4 Campaign steps | waiting | | D3b, E1, E3 |
| P1 Python module | waiting | | D3b |

## Gates

| Gate | State | Result |
|---|---|---|
| 1 Reading | partly tested | Works in outposts. Explorable areas and target are open, see below |
| 2 First commands | not tested | |
| 3 First vanquish | not tested | |

Decisions are in `decisions.md`.

On Linux, building needs `libxkbcommon-dev` and `libxkbcommon-x11-dev`. With `gcc-mingw-w64-x86-64`,
`cargo check --target x86_64-pc-windows-gnu -p rust4gw -p gw-memory` checks the Windows code too.

## Found in the original

Ported as it is, unless noted.

- `UseSkillEx` (`Utils.au3`) looks for the energy cost in `Unknown4`, which no longer holds it: the check never stops a skill.
- `GetAgentArray` (`GWA2.au3`) lets agents of type 0 through every type filter, and without a type returns only those. `Game::agents`
  returns all kinds and leaves the choice to the caller.
- `GetAreaVanquished` (`GWA2.au3`) also says yes when the number of foes cannot be read. Here that is an error.
- `GetHeroCount` (`GWA2.au3`) counts the heroes of other players too.
- `ResolveDirectBranchTarget` (`Utils.au3`) uses `And` instead of `BitAND`: a short jump back gets a wrong address. Only
  `remove_friend` uses it. Correct it in `scan/steps.rs` before that command is built, because calling a wrong address can crash.
- The scan never compares a byte that did not match as a new beginning, so `56 8B` is not found in `56 56 8B`.
- Only the first place of an assertion text counts, even inside a longer text. `frame` is the likeliest to go wrong.
- `$MAP_IDS` and `$QUEST_IDS` list some names twice, so one map and eight quests have no display name.
- 20 upgrade patterns in `Utils-Items_Modstructs.au3` have 7 digits instead of 8. Check them before the loot package.
- Some materials and shields share an item ID, such as 942. Loot cannot go by the ID alone.

- `ScanForCharname`, second pattern: 6 bytes long, but the pointer is read at +4. If the character name is missing, look here first.
- `ScanMemoryForPattern` ignores upper and lower case in bytes, so it can find a wrong place.
- `IsSkillRecharged` counts a skill as ready only at 0 or exactly now, not when the time has passed.
- `unflag` in campaign steps ignores `heroes` and calls everyone back (D3).

## For the user to confirm

- The example of Mount Qinkai in `bot-format.md` uses fields of phase 3, so it cannot be played in phase 2 as it is written.
- Without a name in `gw-data`, the map IDs 192, 451, 592 and 877 to 879 count as mistakes in bot files.

## Gate 1: how to test

Start Guild Wars without AutoIt on that client, go to an outpost with a few heroes, then in the repository:

```powershell
cargo run -p gw-api --example read_game
cargo run -p gw-api --example read_game -- --repeat 120
```

It only reads. During the second one, enter an explorable area. Compare character, map, party, skills and nearby agents with what
the game shows, and with the AutoIt version afterwards. Windows may ask for administrator rights.

## Gate 1: result so far

Tested on 2026-12-22 on the user's PC with 859d0d6: login screen, character screen, two outposts and the travel between them.
Only reading, nothing was injected. The game kept running normally, and no administrator rights were needed.

- Compared with the screen and right: character name, map (643, 644), party of 8 with 7 heroes, normal mode, health, energy,
  and activation and recharge of one skill, so recharge is in seconds.
- 60 reads in 60 s with two map changes: only `NotLoaded` errors, in the two reads while loading. A whole run takes about 1 s.
- Three patterns are missing, all only for commands: `SetDifficulty` (pattern not found), `DropHeroBundle` (no call at
  0x0064025e) and `LockHeroTarget` (no call at 0x006402a6).
- At the login and character screen the map is 0, an outpost, not loaded.
- The ping is 10 ms, its lower limit, at the login and character screen and for a few seconds after each map change.

Still open:

- Target: stayed 0 when a hero was chosen in the party list of an outpost. All heroes had no agent there. Perhaps heroes have
  none in outposts. Choose an NPC to find out.
- Explorable areas: hero agents, foes, vanquish counts, adrenaline and recharging skills. Not tested at all.
- Faction points were read, but not compared with the game.
- Addresses were not compared with those of the AutoIt version.

This needs the user's PC: a session in the cloud cannot test it.

## Gate 2: how to test

Only the user does this, on a character that may lose a fight, without AutoIt on that client. First in an outpost, then in an
explorable area:

```powershell
cargo run -p gw-api --example first_commands -- --check
cargo run -p gw-api --example first_commands -- --step
cargo run -p gw-api --example first_commands -- --target
cargo run -p gw-api --example first_commands -- --skill 1
cargo run -p gw-api --example first_commands -- --repeat 30
```

`--check` changes nothing. It must say "Main loop: as expected". If not, stop there and send the output. Everything after it puts
code into the running game. Start the program again in the middle of the last one, and change the map a few times.
Send back the output (it holds no names) and whether the game stayed stable.

## Only the game can show

For gate 1:

- Whether all 60 patterns are found (`Scan.missing`), and the addresses match those of the AutoIt version.
- Whether a partly readable piece of memory gives its readable part.
- All offsets, the distance of 0xA4 between skills, and whether an agent's own ID is its place in the list.
- Recharge in the skill table: taken as seconds, never used in the original.

For later gates, `gw-sim` assumes these:

- While a map loads, party, target, skill bars and vanquish cannot be read, and the map ID changes halfway.
- After resigning the party is defeated after a moment while the player lives.
- A skill used out of range makes the player walk to the target first.
- The vanquish counts are 0 in normal mode. So check hard mode too, or a run in normal mode looks finished (D1).
- A party whose only way to revive is a Resurrection Signet counts as wiped for the bot but not for the game (D2).

For gate 2:

- Whether MainStart holds `8B EC D9 45 08`, whether the five injected functions take their arguments as the original assumes,
  and whether stopping the threads for the moment of the change works.
- Which maps throw commands away. Talking and dialogs cannot be checked by reading: a lost one goes unnoticed.

For gate 3:

- Whether the push through the exit works at the real portal, and the shrine of Mount Qinkai is in sight from the entry.
- Whether the dialogs of the blessing are still right. The character must carry 150 gold.
- Whether the defeated state is set after resigning.
- Whether a cast is seen as finished, attack times fit, and hero agents stay readable when far away.

## Open questions

See the end of `plan.md`.
