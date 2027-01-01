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
| C2 Hook and first commands | merged, walking and target tried in an outpost | `main` | gate 2 |
| D1 Travel, NPCs, vanquish state | merged, not tried in the game | `main` | gate 3 |
| D2 Moving and fighting | merged, works in the game in normal mode | `main` | |
| D3a The seven vanquishes as JSON | merged | `main` | |
| D3b Player for JSON bots | merged, not tried in the game | `main` | gate 3 |
| E1 Pathfinding | merged, not tried in the game | `main` | |
| E2 Teams and builds | merged, not tried in the game | `main` | |
| E3a Items: reading, loot, chests, consumables, gold | merged, not tried in the game | `main` | |
| E3b Storage, selling, salvage | merged, not tried in the game, not used by a bot yet | `main` | |
| E4 Campaign steps, party, loot and consumables in all bots | merged, not tried in the game | `main` | |
| W1 Clearing the bags, variants, item settings, run log | merged, not tried in the game | `main` | |
| P2 Functions for farms; Drake Flesh, Skale Fins, Dragon Moss, Mantids, Eden Iris | merged, not tried in the game | `main` | |
| F1 List of all bots (`bots.md`); Lightbringer, Nexus Challenge, Sunspear Armor as JSON | merged, not tried in the game | `main` | |
| P3 Quests, additions to the format, Jade Brotherhood, Kournans, Deldrimor, Tunnels, Voltaic, buyers | merged, not tried in the game | `main` | |
| P4 Corsairs, Skrees, Kappa, Vaettirs | merged, not tried in the game | `main` | |
| P5 `/stuck`, title points, Raptors, Feathers, Cathedral of Flames | merged, not tried in the game | `main` | |
| P6 Area search, Auto Vanquish, Auto Explore | merged, not tried in the game | `main` | |
| P7 Pongmei, WarSupplyKeiran, SpiritSlaves | merged, not tried in the game | `main` | |
| P8 Boreal, Tasca | merged, not tried in the game | `main` | |
| P9 Lightbringer-Sunspear | merged, not tried in the game | `main` | |
| P10 Gemstones, GemstoneTorment, GemstoneStygian, GemstoneMargonite | merged, not tried in the game | `main` | |
| P11 Follower, LDOA | merged, not tried in the game | `main` | |
| P12 Ministerial Commendations | merged, not tried in the game | `main` | |
| P13 Froggy | merged, not tried in the game | `main` | |
| P14 Shards of Orr | merged, not tried in the game | `main` | |
| P15 Fissure of Woe | merged, not tried in the game | `main` | |
| S1 Fighting by rules of the skills (`skill-rules.md`), all ten professions with healing | assassin works in the game (user, 2026-12-23), the others not tried | `main` | |
| P16 Underworld | merged, not tried in the game | `main` | |
| P17 Siege Golems, Spirit Slaves with an assassin, Missing Daughter | merged, not tried in the game | `main` | |
| P18 Varajar Berserkers, Warden, Focus of Hanaku | merged, not tried in the game | `main` | |
| P19 Bukdek Byway, NF Q8, Pongmei with an assassin, Barbarous Shore (two), Rhea's Crater | merged, not tried in the game | `main` | |
| P20 Wajjun Bazaar, Voltaic Spear Farm with a tank, Am Fah 600 | merged, not tried in the game | `main` | |
| M1 Several clients: start, invite, follow, no drawing | works in the game with 2 clients (user, 2026-12-23, without details). Starting the Steam account works too | `claude/project-thread-hoctdd` | |
| P21 Enter a challenge, end an enchantment (injected code version 5) | merged, not tried in the game | `main` | |
| P22 Feathers with an assassin (two), Brightclaw, Wingstorm | merged, not tried in the game | `main` | |
| P23 Underworld Pantheon, Tower of Courage, Chamber Traps, Plains Trainer | merged, not tried in the game | `main` | |
| P24 Kilroy, Glint's Challenge, Ministerial Commendations with an assassin | merged, not tried in the game | `main` | |
| P25 Outcast Halcyon | merged, not tried in the game | `main` | |
| P26 Zodiac, The Four Horsemen, enchantments in Am Fah | merged, not tried in the game | `main` | |
| P27 Elite Tomes, buying materials for consets | merged, not tried in the game | `main` | |
| P28 Reading the world map, what is vanquished and explored, and exits | merged, not tried in the game | `main` | |
| P29 Title Tour | merged, not tried in the game | `main` | |
| P30 Teams in the window | merged, not tried in the game | `main` | |
| P31 General options, whispers, storage, drawing (injected code version 7) | merged, not tried in the game | `main` | |
| P32 Statistics, changing the loot settings | merged, not tried in the game | `main` | |
| P33 Options per bot and presets, chests and experience | merged, not tried in the game | `main` | |
| P34 Record a bot by playing | merged, not tried in the game | `main` | |
| P1 Python module, farm Minotaurs | merged, not tried in the game or on Windows | `main` | |

## Gates

| Gate | State | Result |
|---|---|---|
| 1 Reading | partly tested | Works in outposts. Explorable areas and target are open, see below |
| 2 First commands | partly tested | Walking, target, travel, map changes, skills, fights and a run of 43 minutes work. Starting the program again in the middle of a run is open |
| 3 First vanquish | passed, with Ferndale in place of Mount Qinkai | Vanquished in hard mode at the first try, see below |

Decisions are in `decisions.md`.

On Linux, building needs `libxkbcommon-dev` and `libxkbcommon-x11-dev`, and `window.md` says how to look at the window there.
With `gcc-mingw-w64-x86-64`, `cargo check --target x86_64-pc-windows-gnu -p bot -p gw-memory` checks the Windows code too.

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
- `ValidateAsyncDecodeStr` is looked for by the text "codedString" (`GWA2_Assembly.au3`), which three functions of `Gw.exe` check. The
  first one is wrong, and calling it crashes the game when an NPC opens a dialog. **Not ported as it is**, see decision 121.
- `$MAP_IDS` and `$QUEST_IDS` list some names twice, so one map and eight quests have no display name.
- 20 upgrade patterns in `Utils-Items_Modstructs.au3` have 7 digits instead of 8, so they never match. See decision 84.
- Some materials and shields share an item ID, such as 942. Loot cannot go by the ID alone.

- `ScanForCharname`, second pattern: 6 bytes long, but the pointer is read at +4. If the character name is missing, look here first.
- `ScanMemoryForPattern` ignores upper and lower case in bytes, so it can find a wrong place.
- `IsSkillRecharged` counts a skill as ready only at 0 or exactly now, not when the time has passed.
- The vanquishes start `TrackPartyStatus` but never ask `IsRunFailed`, so the limit of 5 wipes has no effect there.
- `fightTimeout` in `MoveAggroAndKill` starts once for a whole walk, so a long fight uses up the time of the walk.
- `GetGoldForShrineBenediction` wants 150 gold but withdraws only 100.
- `SendChat` drops everything after 120 characters.
- A fight on a found way goes for the nearest foe even if it is out of reach, while another could be reached (`AutoSweep.au3`).
- `LoadAttributes` sends profession 0 for up to 8 s if the change to Monk is lost. `AddHeroByProfession` counts one hero twice.
- `MinotaursFarm` reports a wrong party size and plays on.
- `GetItemReq` never looks at the last modifier. `EL_TONIC_ARRAY` is empty, so everlasting tonics are never recognised.
- "Superb Charr Carving" has no entry in the default loot file. The file says "Lunar Token", the code "Lunar Tokens".
- `HasItemsToSalvage` ignores `@salvage.trophies.nothing`, so the original travels for nothing.
- `FindKit` also searches the storage, and `BuyInTown` can put new kits into the storage.
- `StartSalvageWithKit` and `SafeEnqueue` can loop for ever. Amounts and prices are not checked after a sale.
- `RunFarmLoop` says "Inventory full, pausing" but plays that run first. `InventoryManagementMidRun` identifies golds that are to be
  stored.
- `DrakeFlesh.au3`: the exit is at (-15300, -9000), probably meant to be 9000.
- `UseHeroSkillEx` waits for the skill slot of the player, not of the hero. `FindMiddleOfFoes` gives (0, 0) without foes.
- `AggroAgent`, the Whirlwind loop of `Raptors.au3` and entering Nexus, Sunspear and Glint can go on for ever.
- Test switches are still on in `Brightclaw.au3` and `OutcastHalcyon.au3`.
- `FeatherBuyer` and `BuyAll` withdraw 160,000 and 120,000 gold, but `WithdrawGold` stops at 100,000.
- `Skrees.au3`: the names of the first three hero skills do not fit the build, so the spirits come in another order.
- `Vaettirs.au3`: the time of Shadow Form is set even if the cast failed.
- `Feathers.au3`: with no sensali left it walks towards the point 0, 0. Ours goes on instead.
- `Feathers.au3`: after the 8th try of Eremite's Attack it leaves without picking up loot, even if that try worked. Ported as it is.
- `Raptors.au3`: if all foes are hexed it can look for a target forever. Ours has a limit.
- `WarSupplyKeiran.au3`: since 9fb6ea8 important foes are looked for in the whole compass range, and one out of fight range can
  make the bot stand still for up to 3 minutes. **Not ported as it is:** ours looks only within fight range, as before.
- `SpiritSlaves.au3`: after 60 s dead it travels to the outpost but still takes the setup as done.
- `AutoSweep.au3`: a foe that could not be reached once is ignored for the whole pass, even if it comes and attacks. Ported as it
  is.
- `CoF.au3`, assassin: if Shadow Form is ready but Deadly Paradox is not, nothing else is renewed. Ported as it is.
- A run of `JadeBrotherhood.au3` that reaches its time limit counts as a success.
- `GetPartyPlayerLoginNumber` takes 4 bytes for each player, where an entry has 12. Not used here.
- `GetDistrict` most likely reads an old place. **Not ported as it is**, see decision 212.
- `$SKILL_STRUCT_TEMPLATE` (`GWA2_Assembly.au3`) is 172 bytes long, but skills are 164 bytes apart. The original uses nothing behind
  the field that is too long. **Not ported as it is**, see decision 189.
- `unflag` in campaign steps ignores `heroes` and calls everyone back (D3).

## For the user to confirm

- The example of Mount Qinkai in `bot-format.md` uses fields of phase 3, so it cannot be played in phase 2 as it is written.
- Without a name in `gw-data`, the map IDs 192, 451, 592 and 877 to 879 count as mistakes in bot files.

## Test with 2 clients: how to test

Only the user does this. Close all clients first: the code put into the game is a new version.

1. With the game closed, copy the whole game folder, so that there are two.
2. In the window: Settings, Games, "Add Gw.exe" for both folders, start both, and log in to one account in each.
3. Select the second character and press "Follow" with the name of the first. Then select the first and press "Invite followers".
4. Travel with the first character, go outside, fight, and come back.
5. Start a bot in JSON on the first character while the second follows.
6. Stop following, switch on "Do not draw them", and follow again. After Stop the picture must come back.

Only the game can show:

- That a second client starts, and what happens after an update, when the game starts itself again and loses the change.
- The packet for accepting, and that accepting without an invitation does nothing.
- That both clients give the same number for one party, and that the district is read from the right place.
- That the game goes on while it is not drawn, or while its window is in the background. `ForceGwWindowActive` in the original
  says that a game in the background stops.
- Going back to an outpost with several players.

Not built: followers do not go for the target of the leader, and several of them may heal or revive the same player.

## Gate 1: how to test

Start Guild Wars without AutoIt on that client, go to an outpost with a few heroes, then in the repository:

```powershell
cargo run -p gw-api --example read_game
cargo run -p gw-api --example read_game -- --repeat 120
```

It only reads. During the second one, enter an explorable area. Compare character, map, party, skills and nearby agents with what
the game shows, and with the AutoIt version afterwards. Windows may ask for administrator rights.

## Gate 1: result so far

Tested on 2026-12-22 on the user's PC with 971d9ff: login screen, character screen, two outposts and the travel between them.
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

## Gate 2: result so far

On 2026-12-23, commit fe30ddb, in an outpost:

- `--check`: main loop as expected, not changed yet.
- `--step`: walked 200 units and back. This put the code into the game.
- `--target`: the target changed.
- `--step` with the program started again: it found its own code and worked.
- `--repeat 5`: 198 actions worked, 0 failed.
- The game stayed stable. Its memory went from about 355 to 364 MB in this time. Watch this in a longer run.

Open: using a skill, map changes while commands are sent, starting the program again in the middle, and 30 minutes. The user
chose to go straight to a first bot, `bots/farms/first_try.json`, which uses skills and changes the map twice.

First run of a bot, on ce4efcb, with Augury Rock as its start: travelling there failed three times and the run ended with a message.
Not yet known whether the outpost was not unlocked or the travel command does not work. The user also changed the character in
the middle of the run, and the bot went on with the other character. Corrected: such a run now ends.

Second run, from Kaineng Center through Bukdek Byway, without heroes: **finished after 1:08 without errors or warnings.** Travelling
to a city, travelling back from an explorable area, the exit, reading the walkable ground and finding the way work, and the game
stayed stable over three map changes. So the travel command is right, and Augury Rock was most likely not unlocked. No foes were
met: skills, fighting and heroes are open. For that there were two test bots, `first_fight_*.json`, which are removed now.

First fight, from House zu Heltzer into Ferndale in normal mode with 7 heroes: **three groups of mantises killed in 2:03, nobody
died, and the bot came back by itself.** The player's own skills and the heroes worked, and the game stayed stable. Found:

- At the first start the player got stuck inside the city, on the straight way of `run`. Corrected with decision 107, not yet
  tried in the game. The Ferndale vanquish begins with the same way.
- Not known whether items were picked up. The log now says so in its details, and why an item was left.
- The vanquish counter reads 0 killed and 0 left in normal mode, as expected (see D1 below). To be checked in hard mode.

After the correction the same bot went through at the first start, in 1:50 without errors. The player stood nearly still for a
moment in the city, near 8550, -900, and got past by itself, so the way around was not needed and is still not tried in the game.
All 8 skills of the player were used. Several runs in a row with Repeat went
through too, and the user confirms that **picking up items and Repeat work.** A white weapon was left before, as the default loot
settings say.

**Auto Vanquish in Verdant Cascades,** normal mode, on 2026-12-23: stopped by the user after 5:32. At least 43 foes killed, 13 % of the
map seen. The player died twice and was revived within about 5 seconds, no wipe, no errors. It went after one foe three times with
other places in between, most likely because the foe walks around. Open: a run to the end, and in hard mode.

**Ferndale vanquished in hard mode at the first try,** on 2026-12-23 with e38afc2 and 7 heroes: 242 killed, 0 left, in 43:11. All 121
steps went through, the bot travelled back, and nobody was seen dead. The counter follows in hard mode, and its total grew from 233
to 242 during the run. The memory of the game stayed between 466 and 496 MB. Not yet known: whether the blessing was taken, and
whether the chest that was found was opened.

Still open for the real game: talking, chests, the death of the player or the party,
Python bots, teams and builds, consumables, and everything with the bags.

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

For phase 3 (`read_game` shows builds and the party limit without changing anything, so try that first):

- Whether attribute ranks are read without runes. If not, builds get too few points on characters with runes.
- Whether the three new injected functions (raise and lower attributes, weapon set) are called correctly: a mistake there crashes
  the game. Behaviour, title and weapon set cannot be read back.
- Whether the walkable ground, its planes and the exits are read correctly, and 1.5 s without a change is enough after loading.
- Whether a shrine revives within 120 s, and the way back from it can be walked.

- Whether bags, items on the ground, gold, effects and morale are read correctly, and the commands for items, chests, gold and
  faction work. Whether opening a chest again is harmless.

- Dialogs that NPCs offer, hero skills, skipping cinematics, and whether a carried bundle reads as weapon type 0.
- The special parts of the EotN steps: levers, bear form, kegs, golem.
- **Selling and salvage destroy items for good.** Run the dry run (`gw_engine::plan`) first and compare it with the bags, then try
  single cheap items. Open: what `Equipped` says for weapon sets that are not in hand, whether trophies can be salvaged, the
  confirmation when salvaging gold and purple items, and where the merchants stand.

For phase 4:

- Whether `gw-python` starts on Windows with the embeddable Python package next to it (`docs/python.md`), without a console window.
- 20 runs of the farm Minotaurs.
- For each of the other farms: whether the build survives, foes come together where they should, `aggro` notices them, hero skills and
  flags arrive in time, and resigning brings the party back to the exit. Drake Flesh and Dragon Moss need their quests.
- Buying from traders: try it with a small `amount` and `gold` first.
- Quest states, abandoning and taking a quest again, dungeon doors and keys, the other part of Slavers' Exile.
- Vaettirs: Arcane Echo turning into another skill, getting free with Heart of Shadow, the dialog of the Norn.
- Auto Vanquish and Auto Explore: large maps with several levels, narrow doors, going on after a shrine, how long an area takes.
  Try Auto Explore in a town first, then Auto Vanquish in a small area.
- Record Outposts: whether the search stays away from the exits of towns, whether travelling works to all that the game calls unlocked,
  such as arenas and those of the other faction, and how long an outpost takes.
- Pongmei: whether the build survives. Real chests up to 5000 away, also for Skale Fins and Skrees, which now look that far too.
- Boreal and Tasca: whether the builds survive, whether all points can be walked in a straight line, whether the heroes at the
  entrance reach the player with their skills, and in Tasca which flag wins, that of each hero or that of the party.
- Boreal: whether it loads for a character without Shroud of Distress, Heart of Shadow or Death's Charge.
- Lightbringer-Sunspear: whether the wurm is found and the skill bar that is read changes on it, whether the heroes enter theirs,
  whether the tome and the boss item are the nearest things on the ground, and `gw.items.drop_bundle` on a wurm.
- Follower: whether header 0x33 follows a player, also around walls, and whether other players of the party are seen outside.
- LDOA: `/bonus` and its weapons, the dialogs of the first quests, all routes, and whether fleeing at low health is fast enough.
- Gemstone farms: whether the exits lead to the right area and resigning works there, whether Zhellix has model 5272, whether the
  builds survive, foes gather as planned, and traps and visages kill, whether the two quests leave the log after a run, and
  whether the maximum energy is right after changing weapons.
- Rules for skills: whether the combo point of a foe is read right (1 lead, 2 off-hand, 3 dual), how soon after a hit it shows, whether
  blind stops the attacks, and what the combo numbers of the skills mean. The log with details shows all of it.
- Healing by rules: whether health, hexes and conditions of heroes are read right, whether spells reach them, and whether ashes of item
  spells are recognized (weapon type 0). Whether corpses and spirits are counted right.
- Ministerial Commendations: whether dialog 0x84 enters the mission and Miku has the agent ID 58, when the foes turn hostile, and
  whether the build survives.
- Froggy: whether the straight ways work, also after a wipe, whether the door opens and which type the boss key has, whether the
  quest has its reward when the boss dies, and whether the party gets back to Sparkfly Swamp.
- Shards of Orr: whether the torch has model 22342 and falls down at death, whether braziers stay lit after a wipe, whether the
  three doors open, whether shrines and Powerstones work, and the same points as for Froggy.
- Fissure of Woe: whether the scroll takes the party in, and in a Pantheon week `/kneel` and the talk with the champion, whether the
  chests are found, whether Rastigan, the mage and the griffons arrive, and how long a run takes. Try a variant with a scroll first.
- Underworld: the entry as for the Fissure, whether the Reapers move the party, whether the time limits of the quests are long enough,
  whether Restoring Grenth's Monuments gets its reward, and whether a party survives.
- The user's own farms: whether the builds survive and the groups come together, whether `gw.skills.start_skill` queues a spell
  behind another one, and the ways out. Spirit Slaves with an assassin and Focus of Hanaku: whether the attack skills are used in
  time (decision 156). Siege Golems: whether the echo is timed right. Missing Daughter: the time from Earthquake to Aftershock.
- The user's own chest runs: whether the builds survive, whether the chest of Bukdek Byway is at its place after entering twice, and
  in Rhea's Crater whether the player comes back at the shrine while the heroes still live. The same question for Am Fah.
- Voltaic Spear Farm with a tank: the ID of the wing of Thommis. This original says 620, that of Voltaic 577, so one is wrong.
- P21: whether the challenge starts with the number 0 and how long loading takes, and which target Recall has in the list of
  maintained enchantments (`gw.skills.maintained()` shows it). Guild Wars has to be restarted once before this version.
- P22: whether the four builds survive, whether models 2038 (Brightclaw) and 3714 (Wingstorm) are right, whether 2.5 seconds
  are enough for the pull with the bow, and whether the heroes clear both groups of Wingstorm within 95 seconds.
- P23: whether the builds survive, copies made by Echo, and whether the targets on the isle count as foes. The Plains Trainer
  calls model 2376 Banished Dream Rider, `GWA2_ID.au3` gives that name to 2377: the order of killing may be wrong.
- P24: whether a player who was knocked down by Kilroy's foes has 0 energy and is not marked as dead, whether the dragon has
  model 1816, whether Glint's old builds hold, and when the assassin has to place the spirits in Ministerial Commendations.
- P25: which answers Rion offers (the log says so) and whether the first one starts the fight.
- P26: whether the scroll works from House zu Heltzer, whether heroes and mode can be set in the outpost of the Warren,
  whether resigning leads back there, and whether the jump back with Recall works.
- P27: whether the bosses are where the routes lead, and whether the profession that is read for them is right (in the log).
- P28: compare `cargo run -p gw-api --example read_game` with the world map (key M): vanquished areas, unlocked outposts, missions, and the
  square the player is in. Whether walking uncovers the 8 squares around, and how soon a new vanquish shows up.
- P29: whether the listed exits are real ones and lead where the bot thinks, whether small outposts send heroes away and they
  can be added again, and how long planning takes with all maps. First try: Vanquisher with one campaign, next to an area that is left.
- P30: whether heroes and builds of a real party are read correctly, also mercenaries, and whether codes copied in the game can be pasted.
- P31: whether whispers are counted and the taskbar flashes, whether the status arrives at friends, whether the storage window
  opens, whether drawing goes off and on, and whether the effects of the Trifecta, the feast and the scouting items show up.
- P32: whether bags, gold and titles can be read right after a run, and whether Kurzick and Luxon are titles 5 and 6.
- P33: whether experience is read correctly and still grows at level 20, and whether every opened chest is counted.
- P34: whether the clicked answer is seen, whether exits are recognised and lead out again when played, and whether levers show up
  as targets. The limits of 1500 units for a kill and 60 units for thinning the path are guesses.
- Window in the design "Workbench": only seen on Linux. On Windows: whether its font shows up, whether the map follows a real run (place, heroes,
  foes, killed ones), and whether the ground of a map that is not in `world/ground.db` is read from the game.
- Known and open: `farm::use_object` waits for a revival when the player dies far away from the object, though it promises an error.
  Shards of Orr gets around it. Froggy's door could be affected.
- **Talking in campaign runs crashed the game** (2026-12-23), because the scan found the wrong function for the text of dialogs.
  Corrected with decision 121. The user tried it in the game on d94de33: "Seems to work". A game that an older version has changed
  has to be restarted once, or it still crashes at any NPC.
- Python bots on the user's PC: Minotaurs started, stopped and played to the end on the simulated game, without the window.
  In the game: **Mantids** travelled, loaded both builds, left the outpost, went to its place and came back, but did not see the
  mantids, because idle foes were left out (decision 130). With the fix (1e30c7a): **18 of 20 killed in 1:36**, all three groups
  pulled, all 8 skills used, 6 items picked up, lowest health 44 %, no warnings. The first script to work in the game.
  The second run failed: the player waited among foes that had come early, and died. Corrected with decision 135, to be tried.
  Third run, still without that: all 20 killed in 1:42, lowest health 39 %.
- Keiran: equipping the bow, the two dialogs, finding Miku and moving behind her.
- Spirit Slaves: **whether the wurm can be entered** (least certain), its slot 5, when the slaves come together.
- `/stuck`: whether it frees the player. Title points: whether the offsets are right.
- Raptors: whether they come together, whether the boss shows the attack stance, which NPC gives the Asura blessing.
- Cathedral of Flames: where the player stands after resigning. If that is more than 1500 from Gron, every run goes in twice.
- Entering Nexus Challenge and Sunspear Armor: outpost and mission share one map ID, which `gw-sim` cannot show.

For maps and foes (`recordings.md`), checked with three recorded runs of Mantids in hard mode by the user on 2026-12-23, with 2ac2f0a:

- Attack time and factor are there: 1.75 s times 0.67 for the mantids. Health is 680 at level 25, as the wiki says. The three groups
  stand at the same places in all runs, up to 556 apart. All 20 mantids died each time.
- Wrong and corrected since, to be checked with the next recording: the armor was missing from `worn`, running counted as patrol, and an effect that was renewed was not written.
- Armor is found by a guess: it lies in the bag of the weapon in use, which none of the bags of the original is.
- Still open: whether attributes with runes, overcast and titles are what the game shows, and how long a look takes now.
- Shadow Form was off for up to 0.6 s in one run, because the bot asks only every 0.5 s whether it is ready, as the original does.

For recordings (`recordings.md`), tried on 2026-12-23 with b1ce908, by hand in an outpost: a look took at most 4 ms, no errors in
301 looks. 2989 skills were saved. The areas are all distances, and Healing Signet has 82 to 172, so scaling is read from the right
place. Overcast was wrong for most skills and is corrected. Then 60 s and 168 s of Auto Vanquish in Verdant Cascades were recorded next to
the running bot, without errors: places, `died`, `casts` and `recharges` are there. The summary counted corpses as kills and made
one fight of many, which is corrected. Still open:

- Why Death Blossom and Fox Fangs begin far more often than they recharge (20 to 1, 14 to 5), while Jagged Strike has 8 to 8.
- Whether agents have the same numbers in all clients of a party.

Answers by their text (decision 513), still to be tried: a `talk` with a text such as `"I have a few questions."`, on a second page
too, and whether a recording by hand writes the texts of your answers.

The live map and the recordings in the window, so far only tried with the simulated game and with 35 recorded files:

- Whether the map in the window follows a real run, and the picture of the ground fits to where everybody is.
- Whether "Record" on the page "Recordings" writes a file while you play yourself, with hits and skills, and opens it at the end.
- How long the list takes with all your files. 35 of them with 477 MB took about 3 seconds in a debug build.

The bot Mantids as a JSON bot (decision 942), so far only tried with the simulated game:

- Whether a whole run goes as before: the way out and back in, the shouts of the hero, the three groups, Shadow Form without a gap, the kill, loot and chests.
- Whether the next run begins at once after the player has died.

The bot for Nicholas the Traveler, so far only tried with the simulated game:

- Whether he is known by his name, and the first answer of his dialog is the one that says yes. In other languages than English his name may begin
  with other letters than `Nichol`.
- What he says once the account has its five gifts. The wiki does not have the words. The bot goes by the gifts in the bags.
- Whether the exits of Zos Shivros Channel, Zin Ku Corridor, Imperial Sanctum, Dasha Vestibule, Lair of the Forgotten, Central Transfer
  Chamber and The Black Curtain lead to where `BEHIND` in its script says.
- How long the farms take, and how much they give: `conf/notes/nicholas_farms.json` has it after a few trips.

## Open questions

See the end of `plan.md`.
