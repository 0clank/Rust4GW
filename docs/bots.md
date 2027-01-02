# Bots of the original

Every file in `src`, how it can be ported, and what is still missing for it. The last part proposes an
order. The user decides. Everything that is not obsolete is ported now. Most of it still has to be tested in the game.

As of 2026-12-23.
Of this list, the vanquish of Ferndale and the farm Mantids have been played in the game with the new program. Both worked.

| | Files |
|---|---|
| JSON, ported | 20 |
| Script, ported | 64 |
| Script, open | 0 |
| Part of the program, ported | 3 |
| Part of the program, open | 0 |
| Obsolete | 14 |
| **All** | **101** |

The 29 steps of the Eye of the North campaign are not `.au3` files and are not counted. They are ported, the quests in `bots/campaign` and the
11 missions in `bots/missions/eye_of_the_north`. The steps of the other campaigns there are not from the original, see decisions 994 to 996.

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

The table counted 64 files when it was made: the 62 scripts open then except Conset Buyer and Thommis, and the 4 dungeons that are JSON.
**P, H and E are used by the most bots. P, H, E, I and B together open 28 of 64.**

## Farms (40 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| Minotaurs | Kills minotaurs with heroes | script | yes | yes | - | ported |
| Lightbringer | Lightbringer points with a full team | JSON | yes | yes | - | ported, in `bots/titles` |
| DragonMoss | Dragon moss in Drazach Thicket: fibers, shields | script | yes | yes | H I P | ported |
| DrakeFlesh | Drake flesh | script | yes | yes | H P | ported |
| EdenIris | Picks iris flowers in pre-Searing | script | yes | yes | P | ported |
| Feathers | Feathers, solo | script | yes | yes | - | ported, without the drink for walking faster in the harbour |
| JadeBrotherhood | Jade bracelets, items with requirement 8 | script | yes | yes | - | ported |
| Kournans | Items with requirement 8, runes | script | yes | yes | - | ported |
| Mantids | Mantids in Wajjun Bazaar: celestial weapons, chitin, dust | script | yes | yes | H I P B | ported |
| Raptors | Raptors: loot and Asura points | script | yes | yes | - | ported, without the build for dervishes, which its file says does not work |
| SkaleFins | Skale fins | script | yes | yes | P B | ported |
| Corsairs | Corsairs in the mission Moddok Crevice | script | yes | yes | - | ported |
| Skrees | Skrees in Forum Highlands: spears, feathers | script | yes | yes | - | ported |
| Lightbringer-Sunspear | Both titles, with a junundu | script | yes | yes | - | ported, in `bots/titles` as `lightbringer_sunspear` |
| FoWTowerOfCourage | Obsidian shards in one part of the Fissure of Woe. Pantheon week | script | yes | yes | - | ported, in `bots/missions` as `fow_tower_of_courage`, next to the other bots of the Fissure. Free in a Pantheon week, or with a scroll as a variant. The other outpost is a variant too |
| CoF | Cathedral of Flames: bones, relics. Has a second, own build as assassin | script | yes | yes | - | ported with both builds, as `cathedral_of_flames` |
| SpiritSlaves | Spirit slaves in the Shattered Ravines: dust, bones | script | yes | yes | - | ported |
| Zodiac | Zodiac weapons in Urgoz' Warren | script | yes | yes | - | ported. A scroll is only used to get into the outpost of the Warren: it stays there, and further runs begin there. In the bonus week of the Factions elite missions it goes in for free, as in the original |
| Kappa | Kappas in the Undercity: shields, celestial weapons | script | yes | yes | - | ported |
| Vaettirs | Vaettirs in Jaga Moraine: loot and Norn points | script | yes | yes | - | ported |
| Gemstones | The 19 waves at the Gate of Anguish. Watches an NPC | script | 9 | yes | - | ported, with the nine entries as variants |
| GemstoneStygian | Stygian gemstones | script | yes | yes | - | ported, with all three professions |
| GemstoneTorment | Torment gemstones | script | yes | yes | - | ported |
| GemstoneMargonite | Margonite gemstones, with four professions | script | yes | yes | - | ported, with all four professions |
| EliteTomes | Elite tome of a profession, from a boss in hard mode | script | one per profession | no: in the README, but new, and nothing says it was tested | - | ported, as `elite_tomes`, with the professions as variants. It does not remember where it has killed one |
| FeathersSin | Feathers with an assassin | script, variant of Feathers | yes | no: "prototype" | - | ported, as `feathers_sin` |
| FeathersSinFast | The same, faster | script, variant of Feathers | yes | no | - | ported, as `feathers_sin_fast`. It is the one above without the rest between two groups |
| UWChamberTraps | Traps in the first room of the Underworld. Pantheon week | script | yes | own | - | ported, in `bots/missions` as `uw_chamber_traps`, next to the other bots of the Underworld. Free in a Pantheon week, or with a scroll as a variant. The other outpost is a variant too |
| SpiritSlavesSin | Spirit slaves with an assassin | script, variant of SpiritSlaves | yes | own | - | ported, as `spirit_slaves_sin`. Shares `shattered_ravines.py` with SpiritSlaves |
| SiegeGolems | Siege golems in Talus Chute, outside of Ice Caves of Sorrow | script | yes | own | - | ported |
| MissingDaughter | The Jade Brotherhood of the quest of the same name, as elementalist with 3 heroes | script | yes | own | - | ported |
| VarajarBerserkers | Berserkers in Varajar Fells: horns | script | yes | own | - | ported |
| Wingstorm | One foe, by the pattern of Brightclaw | script | yes | own | - | ported. Shares `spirit_boss.py` with Brightclaw |
| Warden | Wardens in Arborstone | script | yes | own | - | ported |
| FocusHanaku | Focus of Hanaku in Rhea's Crater. Its file calls this version "chain-stable" | script | yes | own | - | ported |
| Brightclaw | Chkkr Brightclaw in Jade Flats | script | yes | no: a switch for testing is still on | - | ported, without that switch: it kept the bot from resigning after a run. Shares `spirit_boss.py` with Wingstorm |
| OutcastHalcyon | Outcasts in Boreas Seabed, by the quest Protect the Halcyon | script | yes | no: test mode is on, and the file says how to do the first test | - | ported, as `outcast_halcyon`, without the test mode, its recorder and its marks. The answer that Rion gets is read from his dialog: the original clicks with the mouse |
| Vanquish | Jokanur Diggings to Zehlon Reach, by looking for foes | obsolete | yes | own | | |
| Vanquish Blacktide Lahtenda | The same from Blacktide Den to Lahtenda Bog | obsolete | yes | own | | |
| VarajarBerserkersPathRecord | Records the path for its bot | obsolete | yes | | | |

## Missions and dungeons (19 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| NexusChallenge | Mysterious armor pieces | JSON | yes | yes, but its last change is marked "not tested" | - | ported |
| SunspearArmor | Sunspear armor pieces | JSON | yes | yes | - | ported |
| Deldrimor | Deldrimor title in Snowman Lair | JSON | yes | yes, with times of its author | - | ported, in `bots/titles` |
| TunnelsOfTheForsaken | Dungeon with three floors | JSON | yes | yes, tested by its author | - | ported, without M |
| TunnelsOfTheForsakenCustom | The same with another team, and one point instead of four on floor 2 | JSON | yes | own, and its file calls it a prototype | - | ported, without M |
| Voltaic | Voltaic spear in Slavers' Exile | JSON | 5 | yes in normal mode, "not tested" in hard mode | M; for the team of the original also switching skills of heroes | ported for your own team, with the three variants. The fifth entry, with the fixed team, is left out |
| UnderworldPantheon | First room of the Underworld. Only in a Pantheon week | script | yes | yes | - | ported, in `bots/missions` as `underworld_pantheon`. Free in a Pantheon week, or with a scroll as a variant. The other outpost is a variant too |
| GlintChallenge | Defends the baby dragon: Brotherhood armor. Its file says that the builds are outdated | script | yes | yes | - | ported, in `bots/missions` as `glint_challenge`, with the outdated builds |
| WarSupplyKeiran | War supplies, as Keiran | script | yes | yes | - | ported, in `bots/missions` |
| Kilroy | Kilroy's dungeon, with the fists | script | yes | no: "not proven survival safe" | - | ported, in `bots/missions` |
| FoW | The whole Fissure of Woe | script | yes | yes | - | ported, in `bots/missions`, for your own team. Free in a Pantheon week, or with a scroll as a variant. The other outpost is a variant too |
| MinisterialCommendations | Commendations in A Chance Encounter | script | yes | yes | - | ported, in `bots/missions`, without the drink for walking faster in the town |
| MinisterialCommendationsSin | The same with an assassin | script, variant | 2 | own | - | ported, in `bots/missions` as `ministerial_commendations_sin`. Shares its code with the one above. The second entry, without builds, is your own team |
| Froggy | Bogroot Growths | script | 2, and one test | yes | - | ported, in `bots/missions`, for your own team, with the fixed team as a variant. Without the test entry, which only opened the panels of the heroes |
| SoO | Shards of Orr | script | 8 | yes | - | ported, in `bots/missions`, for your own team, with the fixed team as a variant. The six entries that only differ in which part of a conset or which summoning stone they use are left out |
| Underworld | The whole Underworld | script | yes | yes in normal mode, "not tested" in hard mode | - | ported, in `bots/missions`, for your own team. Assassins and ritualists get the build of the original, which the quest The Four Horsemen needs, and all others leave that quest out. Free in a Pantheon week, or with a scroll as a variant. The other outpost is a variant too |
| UnderworldPlainsTrainer | Practises a part of the Underworld on the Isle of the Nameless | script | yes | no | - | ported, in `bots/missions` as `underworld_plains_trainer`. The original is not finished. The bot practises on the isle, and what it does in the Underworld is a variant, free in a Pantheon week or with a scroll |
| VSF Perma Tank | Voltaic spear with an assassin as tank | script | yes | own | - | ported, in `bots/missions`. Like the original, it ends once the foes at the wall are dead, without the chest |
| VSF Perma Tank Thommis | Starts the one above at its second part | script, goes with it | yes | own | - | ported, as a variant of the one above |

## Missions of the story

All 69 are in the list of the window, category Missions, with a group for each campaign and in the order of the story. The list is that of the
[Zaishen Missions](https://wiki.guildwars.com/wiki/Category:Zaishen_Mission_quests), and what each file says is from the wiki too.
Six challenge missions and three elite missions that no bot plays are there as well. Left out are those against other players, the
Zaishen Challenge and Elite on the Battle Isles, the Scarred Psyche of Halloween and Ascalon Academy, which each character has once.

| Campaign | Missions | Can be played | A bot in [Py4GW Reforged](https://github.com/apoguita/Py4GW_Reforged) |
|---|---|---|---|
| Prophecies | 25 | 20, not yet tried | 20, in `json/modular/missions/prophecies`. Missing: Dunes of Despair, Thirsty River, Elona Reach, Augury Rock and The Dragon's Lair |
| Factions | 13 | all: Unwaking Waters and Imperial Sanctum, both won in the game, Zen Daijun, on a way with places of Py4GW, won in the game in hard mode after 8:45, Vizunah Square, won in the game in hard mode after 23:00, where the user had to help after the last gate, Raisu Palace, won in 314 of 400 simulated runs, Tahnnakai Temple, won in 82 of 100 simulated runs, Nahpui Quarter, won in all of 60 simulated runs, Sunjiang District, won in 184 of 200 simulated runs, Arborstone, won in 252 of 260 simulated runs, Boreas Seabed, won in 194 of 200 simulated runs, Gyala Hatchery, won in all of 100 simulated runs, 95 of them with the Master's reward, The Eternal Grove, won in the game in hard mode after 17:47 with the Expert's reward, and after the changes in 191 of 200 simulated runs, 190 of them with the Master's reward, and Minister Cho's Estate, won in the game in hard mode after 12:08 | 3: Minister Cho's Estate and Zen Daijun in the Factions Character Leveler, and Vizunah Square in `Sources/FactionsRunner` |
| Nightfall | 20 | 17, not yet tried | 17: 16 in `json/modular/missions/nightfall`, and Chahbek Village in the Nightfall Leveler. Missing: Pogahn Passage, Dasha Vestibule and Jennur's Horde |
| Eye of the North | 11 | all, not yet tried. They are from the steps of the original | 11 |

As of 26 December 2026, commit `1f39957`. That repository has no licence, so its code cannot be copied (decision 14). Of the 39 bots that are
"not yet tried", the places and the numbers of the answers are from there, with the user's permission. The steps and the goals follow the
[Guild Wars Wiki](https://wiki.guildwars.com), and points that do not decide where the party walks are left out.

What is known about these 39:

- They cannot be simulated, because nobody has recorded their foes. A test checks that the party finds a way to each place, on the ground from
  the files of the game (`apps/mcp/src/mission_ways.rs`).
- Most missions of Nightfall let the party in only with a certain hero. The bot brings it (`party.needs`), if the character has it.
- The bonus is part of most bots, as `optional` steps. Ice Caves of Sorrow, Iron Mines of Moladune, Thunderhead Keep, Ring of Fire, Abaddon's
  Mouth, Hell's Precipice and Tihark Orchard leave it out.
- Guesses: where the first powder keg stands in the Ice Caves of Sorrow, which is where the way there turns back, and how long the party has to
  hold a place, where the wiki does not say it.
- In Gate of Madness the gate of the temple opens once all five rifts are closed. The bot goes from one to the next and then stays, and
  fights whoever is left, until it can go through. After half an hour it gives up.
- In Nundu Bay the player needs the skill Vial of Purified Water in the bar. Without it nobody can harm the harbingers, and heroes cannot use it.

### Which mission to record next

A bot needs the places in a mission and the numbers of its foes, and only a recording has them, see [missions.md](missions.md). All missions of
Factions that can do with the action `mission` are recorded. What has to be carried, such as the urn of Arborstone, and where it is put down, such as
the spear of Boreas Seabed, can be named with `carry`, see `mission` in [bot-format.md](bot-format.md).

## Runs (11 files)

All are scripts: they time skills while running, and nearly all count lockpicks and open chests.

| Bot | What it does | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|
| Pongmei | Chests in Pongmei Valley | yes | yes | - | ported, in `bots/runs` |
| Boreal | Chests from Boreal Station | yes | yes | - | ported, in `bots/runs` |
| Tasca | Chest run Tasca | yes | yes | - | ported, in `bots/runs` |
| BukdekByway | One chest in Bukdek Byway | yes | own | - | ported, in `bots/runs` |
| NfQ8ChestRun | Chests on Barbarous Shore, solo | yes | own | - | ported, as `nf_q8_chests` |
| WajjunBazar | Farm in Wajjun Bazaar, not a chest run | yes | own | - | ported, in `bots/runs` as `wajjun_bazaar` |
| PongmeiSin | Pongmei with an assassin. Variant of Pongmei | yes | own | - | ported, as `pongmei_sin`. Shares its code with Pongmei |
| BarbarousShore | One chest on Barbarous Shore | yes | own | - | ported, in `bots/runs` |
| BarbarousShoreFull | The same, the whole map. Variant | yes | own | - | ported, as `barbarous_shore_full`. Shares its code with BarbarousShore |
| OutcastRheasCrater | Chests in Rhea's Crater | yes | own | - | ported, as `rheas_crater` |
| AmFah600SpiritBond | Am Fah with the 600 and spirit bond builds | yes | own | - | ported, in `bots/runs` as `am_fah_spirit_bond`, with up to 4 rounds in a run |

## Titles (2 files)

| Bot | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| LDOA | Legendary Defender of Ascalon, in pre-Searing | script | yes | yes | - | ported, in `bots/titles`. It does not destroy the bonus weapons that it does not need |
| TitleTour | Vanquisher and Cartographer, 15 entries. Reads the world map and searches one map after the other | script | several | no: new, nothing says it was tested | - | ported, as `vanquisher`, `cartographer` and `cartographer_vanquish`, each with the campaigns as variants, which share `title_tour.py`. It does not play recorded missions, as the original brings none, and lists those that have something left |

## Vanquishes (7 files)

Asuran, KurzickDrazach, KurzickFerndale, LuxonMountQinkai, LuxonSilentSurf, Norn and Vanguard: JSON, ported, all registered
and in the README of the original. They are in `bots/titles`, because each of them farms a title.

## Utilities (19 files) and auto (3 files)

| File | What it does | Kind | Registered | Proven | Missing | Size |
|---|---|---|---|---|---|---|
| BoneBuyer, DustBuyer, FeatherBuyer, GraniteBuyer, IronBuyer, BuyAll | Buy materials from the trader | JSON | yes, each | own | - | ported, in `bots/utilities` |
| ConsetBuyer | Buys the materials for consets. Crafting never worked | script | yes | no | - | ported, in `bots/utilities` as `buy_conset_materials`, with a limit for the gold. Without the crafting, as nothing in the original shows how it should be |
| Follower | Follows another player and fights | script | yes | yes | - | ported, in `bots/utilities` |
| AutoVanquish, AutoExplore | Clear an area, or walk through a town, without a list of points. Both record everything for the maps | JSON | yes | own | - | ported, in `bots/auto` |
| AutoSweep | The area search that the two above, EliteTomes and TitleTour use | program | only its map dump | own | - | ported, as the action `sweep`. Scripts have it as `gw.fight.sweep`, which can be ended early. Uncovering the world map is a loop in `title_tour.py` with `gw.world.place_to_uncover`. Without its text pictures of the map |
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
| Vanquish, Vanquish Blacktide Lahtenda | Look for foes in one area each. Auto Vanquish does this for every area |

## Small additions to the format

Built, see `bot-format.md`: `loot` without a `model`, quests, exits into another part of a map, `wait_map` for a mission, and
`buy`.

Not built:

- **Switch skills of heroes off and on in the middle of a run.** Only Voltaic needs it, for its fixed team: one hero must not
  use Frozen Soil before the dungeon.
- **Consumables against the death penalty (M) in JSON bots.** Both Tunnels and Voltaic use them after a wipe, if the user permits
  consumables. Without them they go on with the penalty. Scripts have them: `"morale"` in `use` and `gw.items.raise_morale`.

## Proposed order

1. **Test the ported scripts in the game.** All later scripts build on the same functions.
2. **Deldrimor, both Tunnels, Voltaic and the buyers.** Done.
3. **Small and medium scripts that are proven.** Pongmei, WarSupplyKeiran, SpiritSlaves, Raptors, Feathers, Corsairs,
   Skrees, Vaettirs, Kappa and CoF are done. The others need at most Q, O and C in addition.
4. **The area search,** as a part of the program. Done, with Auto Vanquish and Auto Explore. It replaces the two old vanquish
   bots, and is needed by EliteTomes and TitleTour.
5. **The other proven chest runs and farms:** Boreal, Tasca, Lightbringer-Sunspear, LDOA, Follower and the four gemstone farms
   are done, and Zodiac too, with the command that enters a challenge.
6. **The large proven ones:** MinisterialCommendations, Froggy, SoO, FoW and Underworld are done. They need nearly every function, so
   they are easier once those have been tested in the game. UnderworldPantheon and FoWTowerOfCourage are done. Outside of a
   Pantheon week, they can only be tested with a scroll.
7. **The "own" bots,** in the order in which the user really uses them. Those that are variants go with their main bot.
   All are done.
8. **Last, or not at all:** what is marked "no". Brightclaw, FeathersSin, FeathersSinFast, UnderworldPlainsTrainer,
   OutcastHalcyon, Kilroy, GlintChallenge, EliteTomes, ConsetBuyer and TitleTour are done, so nothing is left. The user wants them all; some may be removed later.
