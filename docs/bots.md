# Bots of the original

Every file in `reference/BotsHub/src`, how it can be ported, and what is still missing for it. The last part proposes an
order. The user decides.

As of main at 4772947. The scripts marked "in work" are being ported now, and with them some of the missing functions.
Nothing in this list has been played in the game with the new program.

| | Files |
|---|---|
| JSON, ported | 10 |
| Script, ported | 1 |
| JSON, after a small addition to the format | 10 |
| Script, in work | 9 |
| Script, open | 53 |
| Part of the program, not a bot | 4 |
| Obsolete | 14 |
| **All** | **101** |

The 29 steps of the Eye of the North campaign are not `.au3` files and are not counted. They are ported, in `bots/campaign`.

## How to read the tables

- **Proven** is only what the source says; nobody measured it.
  - *yes*: the bot is in the README of the original and nothing in its file speaks against it.
  - *own*: a later bot that is not in that README. Nothing says whether it works.
  - *no*: the file itself, or the history of the original, says that it is not tested or not finished.
- **Registered** is whether the bot is in the list of the original window (`BotsHub.au3`: `FillFarmMap`). A number means
  that one file stands for several entries.
- **Size** is the work, not only the length: small is below about 350 lines, medium up to about 700, large above that.
- **Missing** uses these letters. They were found by searching for the calls, so a bot may turn out to need a little more or
  less.

| | Function missing for scripts | Used by | Runs once it exists, together with those above it |
|---|---|---|---|
| P | Pick up items without a fight, by the loot settings | 53 | 1 |
| H | Use a skill of a hero, and wait for its recharge | 30 | 5 |
| E | Effects: is it on, how long still | 31 | 10 |
| I | Count items and free slots in the bags, equip an item | 22 | 15 |
| B | Find and open chests on the way | 21 | 28 |
| C | Use a consumable now | 19 | 37 |
| Q | Quests: state, take, reward, abandon | 18 | 44 |
| O | Use an object: door, lever, chest at the end | 14 | 50 |
| A | Enter an elite area or a challenge | 7 | 57 |
| M | Morale and death penalty | 6 | 62 |
| D | Drop what is carried | 2 | 64 |

The table counts 64 files: the 62 open scripts except Conset Buyer and Thommis, and the 4 dungeons that become JSON.
**P, H and E are used by the most bots. P, H, E, I and B together open 28 of 64.**

## Farms (40 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| Minotaurs | Kills minotaurs with heroes | script | yes | yes | - | ported |
| Lightbringer | Lightbringer points with a full team | JSON | yes | yes | - | ported, in `bots/titles` |
| DragonMoss | Dragon moss in Drazach Thicket: fibers, shields | script | yes | yes | H I P | in work |
| DrakeFlesh | Drake flesh | script | yes | yes | H P | in work |
| EdenIris | Picks iris flowers in pre-Searing | script | yes | yes | P | in work |
| Feathers | Feathers, solo | script | yes | yes | C P B | in work |
| JadeBrotherhood | Jade bracelets, items with requirement 8 | script | yes | yes | H Q P | in work |
| Kournans | Items with requirement 8, runes | script | yes | yes | H Q P | in work |
| Mantids | Mantids in Wajjun Bazaar: celestial weapons, chitin, dust | script | yes | yes | H I P B | in work |
| Raptors | Raptors: loot and Asura points | script | yes | yes | H P | in work |
| SkaleFins | Skale fins | script | yes | yes | P B | in work |
| Corsairs | Corsairs in the mission Moddok Crevice | script | yes | yes | E H P | small |
| Skrees | Skrees in Forum Highlands: spears, feathers | script | yes | yes | E H P B | small |
| Lightbringer-Sunspear | Both titles, with a junundu | script | yes | yes | H P B O D | small |
| FoWTowerOfCourage | Obsidian shards in one part of the Fissure of Woe. Pantheon week | script | yes | yes | E H P A | small |
| CoF | Cathedral of Flames: bones, relics. Has a second, own build as assassin | script | yes | yes | E Q P | medium |
| SpiritSlaves | Spirit slaves in the Shattered Ravines: dust, bones | script | yes | yes | E P O | medium |
| Zodiac | Zodiac weapons in Urgoz' Warren | script | yes | yes | H C P B A | medium |
| Kappa | Kappas in the Undercity: shields, celestial weapons | script | yes | yes | H P B | medium |
| Vaettirs | Vaettirs in Jaga Moraine: loot and Norn points | script | yes | yes | E C P | medium |
| Gemstones | The 19 waves at the Gate of Anguish. Watches an NPC | script | 9 | yes | E I C P | medium |
| GemstoneStygian | Stygian gemstones | script | yes | yes | H I Q P | medium |
| GemstoneTorment | Torment gemstones | script | yes | yes | E I P | medium |
| GemstoneMargonite | Margonite gemstones, with four professions | script | yes | yes | E H I Q P | large |
| EliteTomes | Elite tome of a profession, from a boss in hard mode | script | one per profession | no: in the README, but new, and nothing says it was tested | I P, area search | medium |
| FeathersSin | Feathers with an assassin | script, variant of Feathers | yes | no: "prototype" | E C P B | medium |
| FeathersSinFast | The same, faster | script, variant of Feathers | yes | no | E C P B | medium |
| UWChamberTraps | Traps in the first room of the Underworld. Pantheon week | script | yes | own | P A | medium |
| SpiritSlavesSin | Spirit slaves with an assassin | script, variant of SpiritSlaves | yes | own | E P O | large |
| SiegeGolems | Siege golems in Ice Caves of Sorrow | script | yes | own | E H P | large |
| MissingDaughter | Groups of the quest of the same name, as elementalist with 3 heroes | script | yes | own | H Q P | large |
| VarajarBerserkers | Berserkers in Varajar Fells: horns | script | yes | own | H I P | large |
| Wingstorm | One foe, by the pattern of Brightclaw | script | yes | own | H P | large |
| Warden | Wardens in Arborstone | script | yes | own | E H P | large |
| FocusHanaku | Focus of Hanaku in Rhea's Crater. Its file calls this version "chain-stable" | script | yes | own | E H P | large |
| Brightclaw | Chkkr Brightclaw in Jade Flats | script | yes | no: a switch for testing is still on | H P | large |
| OutcastHalcyon | Outcasts in Boreas Seabed, by the quest Protect the Halcyon | script | yes | no: test mode is on, and the file says how to do the first test | Q P O | large |
| Vanquish | Jokanur Diggings to Zehlon Reach, by looking for foes | obsolete | yes | own | | |
| Vanquish Blacktide Lahtenda | The same from Blacktide Den to Lahtenda Bog | obsolete | yes | own | | |
| VarajarBerserkersPathRecord | Records the path for its bot | obsolete | yes | | | |

## Missions and dungeons (19 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| NexusChallenge | Mysterious armor pieces | JSON | yes | yes, but its last change is marked "not tested" | - | ported |
| SunspearArmor | Sunspear armor pieces | JSON | yes | yes | - | ported |
| Deldrimor | Deldrimor title in Snowman Lair | JSON | yes | yes, with times of its author | additions 1, 2 | small |
| TunnelsOfTheForsaken | Dungeon with three floors | JSON | yes | yes, tested by its author | additions 1, 2, M | small |
| TunnelsOfTheForsakenCustom | The same with another team, and one point instead of four on floor 2 | JSON, variant of the one above | yes | own | additions 1, 2, M | small |
| Voltaic | Voltaic spear in Slavers' Exile | JSON | 5 | yes in normal mode, "not tested" in hard mode | additions 1, 3, 5, M | medium |
| UnderworldPantheon | First room of the Underworld. Only in a Pantheon week | script | yes | yes | P A | small |
| GlintChallenge | Defends the baby dragon: Brotherhood armor. Its file says that the builds are outdated | script | yes | yes | P B O | small |
| WarSupplyKeiran | War supplies, as Keiran | script | yes | yes | I | medium |
| Kilroy | Kilroy's dungeon, with the fists | script | yes | no: "not proven survival safe" | C Q P B O | medium |
| FoW | The whole Fissure of Woe | script | yes | yes | E C Q P O A | medium |
| MinisterialCommendations | Commendations in A Chance Encounter | script | yes | yes | E H C P | medium |
| MinisterialCommendationsSin | The same with an assassin | script, variant | 2 | own | H I C P | large |
| Froggy | Bogroot Growths | script | 2, and one test | yes | E I C Q P O M | large |
| SoO | Shards of Orr | script | 8 | yes | E I C Q P O D M | large |
| Underworld | The whole Underworld | script | yes | yes in normal mode, "not tested" in hard mode | C Q P O A | large |
| UnderworldPlainsTrainer | Practises a part of the Underworld on the Isle of the Nameless | script | yes | no | E Q A | large |
| VSF Perma Tank | Voltaic spear with an assassin as tank | script | yes | own | E H C | large |
| VSF Perma Tank Thommis | Starts the one above at its second part | script, goes with it | yes | own | as above | small |

## Runs (11 files)

All are scripts: they time skills while running, and nearly all count lockpicks and open chests.

| Bot | What it does | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|
| Pongmei | Chests in Pongmei Valley | yes | yes | E I B | small |
| Boreal | Chests from Boreal Station | yes | yes | E H I B | medium |
| Tasca | Chest run Tasca | yes | yes | H I C B | medium |
| BukdekByway | One chest in Bukdek Byway | yes | own | I B | small |
| NfQ8ChestRun | Chests on Barbarous Shore, solo | yes | own | E I B | small |
| WajjunBazar | Farm in Wajjun Bazaar, not a chest run | yes | own | E P | small |
| PongmeiSin | Pongmei with an assassin. Variant of Pongmei | yes | own | E H I B | medium |
| BarbarousShore | Chests on Barbarous Shore | yes | own | E H I P B | large |
| BarbarousShoreFull | The same, the whole map. Variant | yes | own | E H I P B | large |
| OutcastRheasCrater | Chests in Rhea's Crater | yes | own | E I B | large |
| AmFah600SpiritBond | Am Fah with the 600 and spirit bond builds | yes | own | E H Q P M | large |

## Titles (2 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| LDOA | Legendary Defender of Ascalon, in pre-Searing | script | yes | yes | I C Q | medium |
| TitleTour | Vanquisher and Cartographer, 15 entries. Reads the world map and uses the auto bots | program | several | no: new, nothing says it was tested | area search, world map | large |

## Vanquishes (7 files)

Asuran, KurzickDrazach, KurzickFerndale, LuxonMountQinkai, LuxonSilentSurf, Norn and Vanguard: JSON, ported, all registered
and in the README of the original.

## Utilities (19 files) and auto (3 files)

| File | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| BoneBuyer, DustBuyer, FeatherBuyer, GraniteBuyer, IronBuyer, BuyAll | Buy materials from the trader | JSON | yes, each | own | addition 4 | small, all six together |
| ConsetBuyer | Buys the materials for consets. Crafting never worked | script | yes | no | trade in scripts | small |
| Follower | Follows another player and fights | script | yes | yes | P B, other players of the party | small |
| AutoVanquish, AutoExplore | Clear any area without a list of points | program | yes | own | area search | with AutoSweep |
| AutoSweep | The area search that the two above, EliteTomes and TitleTour use. A part of its walking is ported | program | only its map dump | own | | large |
| ActionRecorder, ActionPlayback, PathActionRecorder, CampaignRecorder, CampaignStory, CampaignTests, RecordedBots, OmniFarmer, SharedLootFilter, SupportTeam, TestSuite | see below | obsolete | | | | |

The original also registers entries without a file of their own in `src`: Tonic Spammer (a small script that needs C and the
party title points), Storage and "Sell, Salvage, Stash" (the window does this), and Manual Mode, Tests, Pathing Map Dump and
Dump Party Builds (obsolete).

## Obsolete

| File | Why |
|---|---|
| ActionRecorder, PathActionRecorder, VarajarBerserkersPathRecord | Recorded paths to make bots out of them. Bots are JSON files now, and the points of the old ones are converted |
| ActionPlayback, RecordedBots | Played such recordings. Replaced by the player for JSON bots. The user's own recordings would need a converter |
| CampaignRecorder | Recorded the campaign steps, which are ported |
| CampaignStory | Played the campaign steps. Replaced by the player for JSON bots |
| TestSuite, CampaignTests, and "Tests" | Tests inside the game. Replaced by `cargo test` with the simulated game, and by the gates |
| SupportTeam | Teams of heroes. Replaced by the teams of the user |
| SharedLootFilter | What to pick up, sell and keep. Replaced by the loot and storage settings |
| OmniFarmer | Its own file says "Should not be used - does not farm anything" |
| Vanquish, Vanquish Blacktide Lahtenda | Look for foes in one area each. Auto Vanquish does this for every area. Until it is built, nothing replaces them |

## Small additions to the format

Not built. With them 10 more files become JSON.

1. **`loot` without a `model`:** pick up what the loot settings want, for the chest at the end. Deldrimor, both Tunnels,
   Voltaic.
2. **Quests:** abandon a quest, and leave out a `talk` when the quest log shows that it is not needed. Deldrimor, both
   Tunnels.
3. **An exit into another part with the same map ID:** Voltaic. A `wait_map` that asks for the mission instead of the outpost
   would also make Nexus Challenge and Sunspear Armor safer.
4. **`buy`:** material, amount, and how much gold to take from the storage. The six buyers.
5. **Switch skills of heroes off and on in the middle of a run:** Voltaic, only for its variant with fixed builds.

Tunnels and Voltaic also use consumables against the death penalty (M).

## Proposed order

1. **Finish the nine scripts in work, then test in the game.** They are proven, and P, H, E, I and B come with them or right
   after. All later scripts build on these functions.
2. **Additions 1 to 4, then Deldrimor, Tunnels, Voltaic and the buyers.** Ten files for little work, without a script.
3. **Small and medium scripts that are proven:** Corsairs, Skrees, Pongmei, WarSupplyKeiran, Vaettirs, Kappa, CoF,
   SpiritSlaves. They need at most Q, O and C in addition.
4. **The area search,** as a part of the program. It gives Auto Vanquish and Auto Explore for every area, replaces the two
   old vanquish bots, and is needed by EliteTomes and TitleTour.
5. **The other proven chest runs and farms:** Boreal, Tasca, Zodiac, the gemstones, Lightbringer-Sunspear, LDOA, Follower.
6. **The large proven ones:** MinisterialCommendations, Froggy, SoO, FoW, Underworld. They need nearly every function, so
   they are easier once those have been tested in the game. UnderworldPantheon and FoWTowerOfCourage only when a Pantheon
   week is near, as they cannot be tested otherwise.
7. **The "own" bots,** in the order in which the user really uses them. Those that are variants go with their main bot.
8. **Last, or not at all:** what is marked "no". Ask first whether the original works: Brightclaw, OutcastHalcyon,
   FeathersSin, FeathersSinFast, Kilroy, UnderworldPlainsTrainer, ConsetBuyer. GlintChallenge needs new builds first.
