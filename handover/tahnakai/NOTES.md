# Tahnnakai Temple: handover

Danny's request (2026-12-31): "I have added a recording for Tahnnakai Temple mission. Can you add that into the database and create a bot?
Killing a boss, spawns a NPC, that NPC casts a ability and opens a door. Keep that in mind please. It needs to be build in."

## State

- Base commit: `d072ae32e5346ff667f42ad4c2c8494b8f0e17f7` (`main` on GitHub when this was written).
- There are no commits of this work, so there is no git bundle. All of it is in `uncommitted.patch` (`git apply uncommitted.patch` on the base).
- Not in the patch: `world/world.db`. The recording is NOT in the database yet.

### Done

| What | Files | Tested |
|---|---|---|
| Recorder: a foe that uses a skill far away when it is first seen, and stands there in peace afterwards, gets that place. 7 of the 124 foes of this recording were missing (rangers at -4258,-3232, -2377,-6658, -2475,-6559 and -2620,-5944, ritualists at -4622,-3130 and -5023,-3012, elementalist at 11374,-4125) | `crates/gw-record/src/world.rs`, `crates/gw-record/tests/world.rs` (new test) | All 95 tests of `cargo test -p gw-record --test world` pass. No clippy, no other tests |
| Bot: a goal of a mission can have an `opener`. While no way leads on, the bot goes to that one and stays within 300 of it, before it thinks of whom it guards. Without anybody in sight it goes to the place `at` | `crates/gw-engine/src/walker/mission.rs` (`MissionOpener`), `walker/sweep.rs` (`goes_to_opener`, `goes_near`, `turn_to` takes the goal), `walker.rs`, `lib.rs` | NOT compiled, no test yet |
| Bot format: `"opener": {"model": 3258, "at": [x, y]}`, `at` is optional | `crates/gw-json/src/check/action.rs`, `crates/gw-json/src/tests.rs` (new test) | NOT compiled |

### Left

1. Compile and test the bot part. Test for `crates/gw-engine/tests/missions.rs`: a soul walks to the door and opens it only when somebody is near, while the one who is guarded stands elsewhere.
2. Put the recording into the database, on top of the newest `world/world.db`, with a tool that has the recorder fix: `mcp world "logs/recordings/2026-12-31_15-29-27.862_Auto Vanquish and Explore_5752.jsonl"` first without and then with `--save`. Expected: 1 visit, 124 foes (117 without the fix), 20 doors, 10 new NPCs. Check that no player's name is in `SELECT name FROM npc` and `SELECT text FROM npc_page`.
3. Simulation (`crates/gw-sim/src/mission.rs`, `world/goals.rs`, `crates/gw-simulate/src/missions.rs`). Plan, nothing written:
   - A person (`Npc`) can be a member of a mission's team, so that it comes later. Foes do not attack `Role::Npc`, which fits the recording. It needs a speed, and `walk_ahead` has to move it (`Doing::Walk`), as it only moves `Role::Summoned` now.
   - A deed that makes it use a skill (its slot is added, then `begin_cast` on itself, so the 3 s and the events are real), and a need that it has finished that skill (set in `finish_cast`).
   - In the file: `people` in a team, a deed such as `{"use": {"who": "Kitah", "skill": "Passage to Tahnnakai"}}` and a need such as `{"has_used": "Kitah"}`.
   - The unfinished work of the thread "Fix bot at doors in missions" changes the same files. It adds named `people` with a struct `Person`, `Run`, `Clear`, `TalkedTo`, and `recorded` in teams (foes of the database that only come with a team), which the last room needs. Build on its push.
4. `world/missions/tahnnakai_temple.json` (does not exist) and `bots/missions/factions/tahnnakai_temple.json` (exists as a `planned` stub). Pattern: the two files of Vizunah Square.
5. Simulated runs with the team of the recording in hard and normal mode, compared with the times below.
6. Docs: `missions.md`, `bot-format.md` (`opener`), `bots.md`, `decisions.md`, perhaps `versions.md`. Then all checks, and a push to `main`.
7. Tell Danny where wiki and recording disagree (below), what is guessed, and that only a run in the game shows whether it works.

## The mission (map 217, leads to outpost 284, Zin Ku Corridor)

### From the wiki

https://wiki.guildwars.com/wiki/Tahnnakai_Temple and https://guildwars.fandom.com/wiki/Tahnnakai_Temple_(mission)

- Eight bosses in eight rooms. Each freed soul opens the door to the next room. The souls "do not instantly open the gates when freed, but instead speak some lines of dialogue when you run over to them, and finally cast a spell to open the gates". Each one has other lines.
- Lost if Togo or Mhenlo dies, if the party is wiped out, or if the time is over: 10 minutes for Vizu, and 4 more for each soul that is freed.
- Won when all on the central island of the last room are dead, with Vizu. The Temple Guardians on the bridges and the rangers on the rim need not die.
- Rewards: hard mode master below 30 min, expert below 35. Normal mode 20 and 25.
- Hints: room 4 is the hardest, pull its guardians apart. Room 5 has three elementalists. In room 6 let the patrols come. In room 7 Kaolai's Restoration revives foes when it dies. In room 8 clear one bridge and pull a few at a time.
- The spell is Passage to Tahnnakai, skill 1190, 3 s.
- Disagreement: the wiki lists the bosses as level 24 (28). In the recording they are level 30 in hard mode.

### From the recording (hard mode, by hand, won after about 12:14, nobody lost)

Party: player and 7 mercenary heroes (3 mesmers, 2 necromancers, 2 ritualists). Master Togo (model 3168, ritualist) and Brother Mhenlo (3172, monk), both level 20, go along from the start. The player began at -7004,-7421.

Each soul appears where its boss stood at first, at the moment the boss dies (Vizu's only at the end), stands about 4 s (3.5 to 4.4), walks at speed 250 to its place at the door, talks, and casts for 3 s. The door opens 1.2 to 1.8 s after that, a second door 1.0 to 1.4 s after the first. All souls are level 20 and allegiance npc. Their health was always full, and nobody attacked them, also with a foe 210 away.

| Room | Boss (model) | Soul's model | Boss died at s | Soul appears | Way to its place at the door | There at s | Cast begins after so many s | Doors by plane (opened at s) |
|---|---|---|---|---|---|---|---|---|
| 1 | Kitah (4134) | 3258 | 78.9 | -4822,-2474 | -3787,-3222 | 88.05 | 2.9 | 5 (95.8) |
| 2 | Naku (4135) | 3170 | 132.8 | -1462,-5694 | -2072,-4723; -1863,-4490; -1217,-4436; -1072,-4417; -634,-4720; -269,-4920; 94,-5401; 306,-5399 | 156.8 | 2.8 | 6 (163.9) |
| 3 | Teinai (4136) | 3169 | 213.9 | 2158,-1443 | 2788,-1478 (plane 19); 3086,-1607; 3448,-1910 | 224.0 | 2.6 | 44 (231.5), 9 (232.5) |
| 4 | Karei (4137) | 3170 | 281.7 | 7569,-984 | 7643,-1410; 7658,-1752 (plane 82); 7266,-2148; 6580,-3065 | 294.35 | 5.3 | 10 (304.6), 11 (306.0) |
| 5 | Jaizhanju (4138) | 3169 | 366.8 | 11268,-4170 | 10498,-4917; 10161,-5932; 10106,-6146 | 380.3 | 12.6 | 43 (397.7), 12 (398.7) |
| 6 | Zojun (4139) | 3263 | 469.5 | 10720,-9891 | 10100,-10013 (plane 41); 9676,-10073; 9729,-10228; 10227,-10975 | 481.9 | 6.2 | 46 (492.6) |
| 7 | Kaolai (4140) | 3264 | 560.5 | 8263,-15708 | 7850,-15083 | 566.8 | 3.8 | 13 (575.1) |
| 8 | Vizu (4133) | 3334 | 641.5 | 3037,-9734 at 724.0, once all others are dead | | | | the mission ends at 734 |

- Not known: how near the party has to be before a soul talks. When a soul arrived, the nearest of the player and the heroes was 78 to about 950 away (Kitah 686, Kaolai about 950). Plan: within 1,000, with the recorded waits. That is a guess and belongs into `sources`.
- While Jaizhanju waited 12.6 s the party was fighting, with the nearest of them 390 to 650 away. Whether that made him wait or his lines are longer is not known.
- The player clicked on Zojun once (at 486.4). The others opened without that.
- The bot has to use the doors next to the souls (44, 10 and 43 and not 9, 11 and 12), as the second doors are 2,500 to 3,000 away from them.
- Centres of the doors: 5 -3460,-3650; 6 710,-5130; 44 4040,-2070; 9 4067,180; 10 6390,-3700; 11 8370,-5500; 43 9840,-6750; 12 12550,-6720; 46 10680,-11600; 13 7560,-14420. Never opened: 8, 14, 15, 26, 27, 29, 34, 35, 37, 39, 48.
- Last room: the 8 Temple Guardians, 4 warriors, 1 mesmer, 2 elementalists and 8 rangers with the agent numbers 258 to 280 come when Kaolai dies (they were not there at 312 s although in sight, and Kaolai's soul has number 281). Vizu, 2 ritualists, 3 monks and 1 necromancer are there from the start.
- Kaolai's Restoration revived 6 foes at 549.2 s.
- Four foes around -2500,-6500 (2 rangers, a necromancer, a mesmer) were never fought.

The player's way: -7046,-5728; -7225,-3182; -6546,-2423 (fight in room 1); -5620,-2499; -4522,-3195; -3687,-3505; -2572,-4549; -2153,-4856; -856,-4516; 328,-5464; 615,-5246; 1612,-4184; 1989,-3339; 1591,-2353; 2866,-1484; 3483,-2087; 5489,-1892; 6032,-1439; 6505,-1031; 6647,-2620; 6406,-3473; 6029,-4337; 5789,-6099; 7105,-6202; 8487,-5427; 9802,-4683; 9453,-5059; 10071,-4584; 9877,-5588; 9902,-6253; 9889,-7719; 9816,-8434; 9835,-8780; 9663,-9893; 9946,-10784; 10240,-11068; 10610,-11648; 9831,-13057; 9181,-14105; 8887,-14574; 7957,-14941; 7595,-14472; 6551,-13295; 5596,-11829; 5573,-10386; 5508,-9974; 4656,-9399 (bridge, plane 52); 2874,-10367

### Plan for the two files

- Mission: one step for the death of each boss (its soul comes), one 4 s later (it walks), one when it is there and somebody is near (it uses the skill after the recorded wait), one after the skill (the door opens). The time limit as steps that fail at 600 s unless Kitah is free, 840 unless Naku is, then 1080, 1320, 1560, 1800, 2040, and 2280 unless Vizu is.
- Bot: for each room a goal with `dead` for the boss and one with `opener` and `reach` behind the door, all with `guard` for Togo. The last goal is the central island. `guard` takes only one model now, and Mhenlo has to live too.

## Appendix 1: foes by the database tool, without the recorder fix (117 of 124)

```
Tahnnakai Temple (outpost) (217), hard mode: 1 visits, 117 foes in 30 groups
  Group 1, hard mode: 2 foes at -6398, -1740, in 1 of 1 visits, 0 away on average. 2.0 Temple Guardian 4221 of level 26
  Group 2, hard mode: 1 foes at -5476, -2812, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Monk 3898 of level 26
  Group 3, hard mode: 1 foes at -4822, -2474, in 1 of 1 visits, 0 away on average. 1.0 Bound Kitah 4134 of level 30
  Group 4, hard mode: 2 foes at -4313, -1977, in 1 of 1 visits, 0 away on average. 2.0 Afflicted Ranger 3912 of level 26. Walks by (-4226, -2186) (-4810, -2308) (-4734, -2766) (-5084, -2574) (-5210, -2057)
  Group 5, hard mode: 1 foes at -4040, -3023, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (-4040, -3023) (-4622, -2541) (-5016, -2787) (-5172, -2350)
  Group 6, hard mode: 2 foes at -3626, -3512, in 1 of 1 visits, 0 away on average. 2.0 Temple Guardian 4221 of level 26
  Group 7, hard mode: 2 foes at -2666, -6351, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Mesmer 3877 of level 26, 1.0 Afflicted Necromancer 3884 of level 26
  Group 8, hard mode: 4 foes at -1404, -5630, in 1 of 1 visits, 0 away on average. 1.0 Bound Naku 4135 of level 30, 3.0 Temple Guardian 4221 of level 26
  Group 9, hard mode: 4 foes at -798, -4562, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Necromancer 3884 of level 26, 1.0 Afflicted Elementalist 3891 of level 26, 2.0 Afflicted Ranger 3912 of level 26
  Group 10, hard mode: 2 foes at 620, -9525, in 1 of 1 visits, 0 away on average. 2.0 Temple Guardian 4221 of level 26
  Group 11, hard mode: 2 foes at 609, -10854, in 1 of 1 visits, 0 away on average. 2.0 Afflicted Ranger 3912 of level 26. Walks by (508, -10749) (881, -11194) (1211, -11587) (1858, -11848) (2691, -11768)
  Group 12, hard mode: 1 foes at 1532, -11855, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (1532, -11855) (2010, -11930) (2513, -11990) (3086, -12058) (3630, -12122) (4100, -11767)
  Group 13, hard mode: 11 foes at 2138, -1446, in 1 of 1 visits, 0 away on average. 4.0 Afflicted Necromancer 3884 of level 26, 1.0 Afflicted Monk 3898 of level 26, 5.0 Afflicted Warrior 3905 of level 26, 1.0 Bound Teinai 4136 of level 30
  Group 14, hard mode: 3 foes at 2693, -7186, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26, 2.0 Temple Guardian 4221 of level 26
  Group 15, hard mode: 2 foes at 2860, -11855, in 1 of 1 visits, 0 away on average. 2.0 Temple Guardian 4221 of level 26
  Group 16, hard mode: 14 foes at 2848, -9613, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Mesmer 3877 of level 26, 1.0 Afflicted Necromancer 3884 of level 26, 2.0 Afflicted Elementalist 3891 of level 26, 3.0 Afflicted Monk 3898 of level 26, 4.0 Afflicted Warrior 3905 of level 26, 2.0 Afflicted Ritualist 3920 of level 26, 1.0 Bound Vizu 4133 of level 30. Walks by (2196, -9803) (2426, -9551) (2620, -9338) (2838, -9211) (3120, -9309) (3297, -9481)
  Group 17, hard mode: 1 foes at 3988, -7184, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (3988, -7184) (3163, -7050) (2363, -6919) (1669, -7448) (1043, -7994)
  Group 18, hard mode: 1 foes at 4062, -11833, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (4062, -11833) (4541, -11446) (4905, -11152) (5158, -10630)
  Group 19, hard mode: 1 foes at 4952, -7954, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (4952, -7954) (5085, -8210) (5111, -8427) (5136, -8641)
  Group 20, hard mode: 1 foes at 5004, -10917, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Ranger 3912 of level 26. Walks by (5004, -10917) (4833, -11139) (4626, -11408) (4411, -11688) (4214, -11912) (4000, -11936)
  Group 21, hard mode: 2 foes at 5134, -9526, in 1 of 1 visits, 0 away on average. 2.0 Temple Guardian 4221 of level 26
  Group 22, hard mode: 14 foes at 7486, -970, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Necromancer 3884 of level 26, 1.0 Afflicted Monk 3898 of level 26, 5.0 Afflicted Ranger 3912 of level 26, 1.0 Bound Karei 4137 of level 30, 6.0 Temple Guardian 4221 of level 26
  Group 23, hard mode: 3 foes at 7816, -14630, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Elementalist 3891 of level 26, 2.0 Temple Guardian 4221 of level 26
  Group 24, hard mode: 2 foes at 8296, -16579, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Monk 3898 of level 26, 1.0 Afflicted Ritualist 3920 of level 26
  Group 25, hard mode: 7 foes at 8249, -15826, in 1 of 1 visits, 0 away on average. 2.0 Afflicted Mesmer 3877 of level 26, 4.0 Afflicted Elementalist 3891 of level 26, 1.0 Bound Kaolai 4140 of level 30
  Group 26, hard mode: 4 foes at 9905, -6538, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Necromancer 3884 of level 26, 1.0 Afflicted Warrior 3905 of level 26, 2.0 Afflicted Ranger 3912 of level 26
  Group 27, hard mode: 12 foes at 10717, -9821, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Necromancer 3884 of level 26, 2.0 Afflicted Warrior 3905 of level 26, 3.0 Afflicted Ranger 3912 of level 26, 1.0 Afflicted Ritualist 3920 of level 26, 1.0 Bound Zojun 4139 of level 30, 4.0 Temple Guardian 4221 of level 26
  Group 28, hard mode: 8 foes at 11292, -3658, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Elementalist 3891 of level 26, 3.0 Afflicted Monk 3898 of level 26, 3.0 Afflicted Warrior 3905 of level 26, 1.0 Bound Jaizhanju 4138 of level 30
  Group 29, hard mode: 4 foes at 12556, -6560, in 1 of 1 visits, 0 away on average. 1.0 Afflicted Mesmer 3877 of level 26, 2.0 Afflicted Elementalist 3891 of level 26, 1.0 Afflicted Warrior 3905 of level 26. Walks by (12666, -6522) (12632, -6790) (12584, -7160) (12546, -7461) (12514, -7708)
  Group 30, hard mode: 3 foes at 12950, -2665, in 1 of 1 visits, 0 away on average. 3.0 Afflicted Elementalist 3891 of level 26
  hard mode: Afflicted Mesmer 3877, level 26: 5 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 2500, uses Drain Enchantment (11), Stolen Speed (13), Images of Remorse (20), Accumulated Pain (19), Kitah's Burden (10)
  hard mode: Afflicted Necromancer 3884, level 26: 10 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 2150, uses Jaundiced Gaze (1), Vile Miasma (14), Order of Apostasy (27), Bitter Chill (25)
  hard mode: Afflicted Elementalist 3891, level 26: 15 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 2350, uses Mind Burn (58), Air Attunement (24), Lightning Orb (45), Lava Arrows (59)
  hard mode: Afflicted Monk 3898, level 26: 10 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 2200, uses Reversal of Fortune (28), Draw Conditions (18), Ray of Judgment (28)
  hard mode: Afflicted Warrior 3905, level 26: 16 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 1450, uses Endure Pain (18), Auspicious Blow (28), Enraged Smash (56)
  hard mode: Afflicted Ranger 3912, level 26: 27 seen, health 720 (by its level 720), attack time 2.025, speed in a fight 380, speed on patrol 130, notices at 1550, uses Throw Dirt (33), Kindle Arrows (84), Marauder's Shot (94), Broad Head Arrow (33)
  hard mode: Afflicted Ritualist 3920, level 26: 6 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 2500, uses Spirit Transfer (37), Recuperation (6), Life (26), Weapon of Quickening (14)
  hard mode: Bound Vizu 4133, level 30: 1 seen, health 1560, attack time 1.33, speed in a fight 380, notices at 1000, uses Shroud of Silence (1), Disrupting Stab (2)
  hard mode: Bound Kitah 4134, level 30: 1 seen, health 1560, attack time 1.75, notices at 1450, uses Diversion (4), Ether Feast (1), Shatter Hex (1), Images of Remorse (3). MISSING: speed in a fight
  hard mode: Bound Naku 4135, level 30: 1 seen, health 1560, attack time 1.75, speed in a fight 380, speed on patrol 130, notices at 1950, uses Rotting Flesh (1), Wail of Doom (1)
  hard mode: Bound Teinai 4136, level 30: 1 seen, health 1560, attack time 1.75, speed in a fight 380, notices at 1500, uses Aura of Restoration (2), Obsidian Flame (1), Sliver Armor (1), Star Burst (1)
  hard mode: Bound Karei 4137, level 30: 1 seen, health 1560, attack time 1.75, notices at 1600, uses Spell Breaker (1), Spell Shield (2). MISSING: speed in a fight
  hard mode: Bound Jaizhanju 4138, level 30: 1 seen, health 1560, attack time 1.33, speed in a fight 380, notices at 1200, uses Healing Signet (1), Auspicious Parry (3)
  hard mode: Bound Zojun 4139, level 30: 1 seen, health 1560, attack time 1.75, speed in a fight 380, notices at 1400, uses Determined Shot (7), Debilitating Shot (5), Troll Unguent (1), Famine (1)
  hard mode: Bound Kaolai 4140, level 30: 1 seen, health 1560, attack time 1.75, speed in a fight 380, notices at 1800, uses Defiant Was Xinrae (2), Restoration (3), Vengeful Weapon (4), Recuperation (1), Life (4)
  hard mode: Temple Guardian 4221, level 26: 27 seen, health 720 (by its level 720), attack time 1.75, speed in a fight 430, speed on patrol 210, notices at 1150, uses Bed of Coals (23), Smoldering Embers (26), Double Dragon (12), Breath of Fire (25)
Tahnnakai Temple (outpost) (217): 15 NPCs
  Brother Khai Jhong 3318, level 10, at -7504, -10363
  Brother Mhenlo 3172, level 20, at -7259, -3918
  Golgo [Merchant] 3326, level 20, at -6740, -10766
  Jaizhanju 3169, level 20, at 11268, -4170
```

## Appendix 2: each foe of the recording

Seconds, agent number (used again after a death), model, level, then time, x, y, plane, speed and health when it was first seen, and time and place of each death. Names in the middle can be those of a later agent with the same number. The models 4269 to 4289 are spirits.

```
   0.0   45 m4221 L26 element  Temple Guardian          first (0.0, -3777, -3652, 0, 0, 100) dead [(93.1, -3997, -3260)]
   0.0   46 m3912 L26 ranger                            first (0.0, -4258, -3232, 0, 0, 100) dead [(59.8, -5536, -2772)]
   0.0   47 m3920 L26 rituali  Naku                     first (0.0, -4622, -3130, 0, 0, 100) dead [(54.5, -5452, -2735)]
   0.0   48 m3920 L26 rituali  Bound Teinai             first (0.0, -5023, -3012, 0, 0, 100) dead [(70.0, -5289, -2741)]
   0.0   49 m3898 L26 monk     Afflicted Monk           first (0.0, -5476, -2812, 0, 0, 100) dead [(48.4, -5527, -2735)]
   0.0   50 m3912 L26 ranger                            first (0.0, -2377, -6658, 0, 0, 100) dead None
   0.0   51 m3912 L26 ranger                            first (0.0, -2475, -6559, 0, 0, 100) dead None
   0.0   52 m3884 L26 necroma  Afflicted Necromancer    first (0.0, -2604, -6350, 0, 0, 100) dead None
   0.0   53 m3877 L26 mesmer   Afflicted Mesmer         first (0.0, -2727, -6352, 0, 0, 100) dead None
   0.0   54 m3912 L26 ranger   Afflicted Ranger         first (0.0, -2620, -5944, 0, 0, 100) dead [(172.4, -2348, -5055)]
   0.0  189 m4269 L18 ranger                            first (0.0, -4622, -3130, 0, 0, 0) dead [(0.0, None, None), (601.1, 2926, -10336)]
   0.0  191 m4269 L18 ranger   Spirit of Life           first (0.0, -5023, -3012, 0, 0, 100) dead [(15.9, -5023, -3012)]
   5.2   55 m3912 L26 ranger   Afflicted Warrior        first (5.242, -4040, -3023, 0, 0, 100) dead [(54.9, -5932, -2524)]
   5.6   56 m4134 L30 mesmer  BOSS Bound Kitah              first (5.581, -4822, -2474, 0, 0, 100) dead [(78.9, -4822, -2474)]
   5.6   57 m4221 L26 element  Karei                    first (5.581, -3475, -3373, 0, 0, 100) dead [(88.9, -3475, -3373)]
   6.0   58 m4221 L26 element                           first (5.952, -6484, -1825, 0, 0, 100) dead [(28.8, -6484, -1825), (112.3, -1464, -5200), (259.6, 6883, -1382)]
   6.5   59 m4221 L26 element                           first (6.532, -6312, -1656, 0, 0, 100) dead [(31.1, -6416, -1886)]
   7.2   60 m3912 L26 ranger                            first (7.242, -4226, -2186, 0, 0, 100) dead [(64.1, -5893, -2540)]
   8.0   61 m3912 L26 ranger                            first (8.017, -4400, -1768, 0, 0, 100) dead [(39.8, -6248, -2417)]
  17.2  196 m4269 L18 ranger   Kitah                    first (17.209, -4622, -3130, 0, 0, 100) dead [(18.0, -4622, -3130)]
  17.8  198 m4269 L18 ranger                            first (17.79, -5023, -3012, 0, 0, 100) dead [(38.2, -5023, -3012)]
  36.3  197 m4271 L18 ranger   Spirit of Recuperation   first (36.301, -4793, -2792, 0, 0, 100) dead [(78.9, -4793, -2792)]
  39.6   70 m4269 L18 ranger   Bound Karei              first (39.625, -4919, -2911, 0, 0, 100) dead [(59.8, -4919, -2911)]
  64.2  208 m4269 L18 ranger                            first (64.186, -5289, -2741, 0, 0, 100) dead [(68.5, -5289, -2741)]
  79.3  190 m3884 L26 necroma                           first (79.261, -886, -4363, 0, 0, 100) dead [(123.6, -1275, -4397)]
  79.5  210 m3891 L26 element  Teinai                   first (79.49, -895, -4532, 0, 0, 100) dead [(139.4, -1085, -4487)]
  79.7  211 m4135 L30 necroma BOSS Bound Naku               first (79.74, -1462, -5694, 0, 0, 100) dead [(132.8, -1411, -5529)]
  79.9  213 m3912 L26 ranger                            first (79.876, -741, -4628, 0, 0, 100) dead [(126.9, -1743, -4444)]
  80.7  214 m4221 L26 element                           first (80.713, -1465, -5923, 0, 0, 100) dead [(129.8, -1934, -4897)]
  80.7  215 m3912 L26 ranger                            first (80.713, -668, -4727, 0, 0, 100) dead [(134.8, -1724, -4444)]
  80.8  216 m4221 L26 element                           first (80.829, -1224, -5701, 0, 0, 100) dead [(114.4, -1561, -5333), (528.6, 8621, -14827)]
 137.4   60 m3884 L26 necroma                           first (137.371, 1732, -1554, 0, 0, 100) dead [(191.7, 1852, -1952)]
 137.8   46 m3905 L26 warrior                           first (137.816, 1655, -1271, 0, 0, 100) dead [(206.7, 1883, -2998)]
 137.8  112 m3884 L26 necroma                           first (137.816, 2308, -2187, 0, 0, 100) dead [(187.4, 1843, -2022)]
 137.9   55 m3905 L26 warrior  Afflicted Warrior        first (137.919, 1768, -1362, 0, 0, 100) dead [(200.2, 1541, -2775), (343.5, 9639, -4843)]
 137.9  109 m3898 L26 monk                              first (137.919, 2034, -1623, 0, 0, 100) dead [(194.9, 1781, -2054)]
 141.4   48 m4136 L30 element BOSS Bound Teinai             first (141.407, 2158, -1443, 0, 0, 100) dead [(213.9, 1655, -2621), (293.1, 1655, -2621)]
 141.5  226 m3905 L26 warrior                           first (141.51, 2438, -1755, 0, 0, 100) dead [(186.0, 1736, -2715)]
 141.8   57 m3905 L26 warrior  Karei                    first (141.754, 2503, -1721, 0, 0, 100) dead [(193.5, 1797, -2690)]
 142.8  227 m3884 L26 necroma                           first (142.784, 2232, -1036, 0, 0, 100) dead [(206.4, 1095, -2251)]
 143.0  228 m3884 L26 necroma                           first (143.045, 2225, -909, 0, 0, 100) dead [(199.6, 1127, -2298)]
 143.4  229 m3905 L26 warrior                           first (143.388, 2461, -1043, 0, 0, 100) dead [(202.4, 1788, -2920)]
 146.2  199 m3920 L26 rituali                           first (146.241, 2332, -9132, 0, 0, 100) dead [(716.7, 3577, -9355)]
 146.7  224 m3898 L26 monk                              first (146.693, 2998, -8923, 0, 0, 100) dead [(714.6, 3630, -9349)]
 146.9  230 m4269 L18 ranger                            first (146.938, 2332, -9132, 0, 0, 100) dead [(167.2, 2332, -9132)]
 147.7  202 m3898 L26 monk                              first (147.658, 2196, -9803, 0, 0, 100) dead [(719.7, 3554, -9352)]
 217.1   91 m4221 L26 element                           first (217.068, 7041, -1172, 0, 0, 100) dead [(251.5, 6809, -1539)]
 217.6   98 m4221 L26 element                           first (217.572, 7161, -1667, 0, 0, 100) dead [(248.1, 7161, -1667)]
 218.2  106 m4221 L26 element                           first (218.209, 7098, -303, 0, 0, 100) dead [(268.0, 6679, -1189)]
 218.2  205 m3912 L26 ranger                            first (218.209, 7243, -951, 83, 0, 100) dead [(256.1, 6767, -1302)]
 218.7  232 m4221 L26 element                           first (218.66, 7447, -1291, 0, 0, 100) dead [(257.7, 6878, -1368)]
 219.1   75 m4221 L26 element                           first (219.094, 7425, -645, 0, 0, 100) dead [(264.3, 6759, -1207)]
 219.4   70 m4137 L30 monk    BOSS Bound Karei              first (219.391, 7569, -984, 0, 0, 100) dead [(281.7, 7569, -984), (318.7, 7569, -984), (383.3, 7569, -984)]
 219.4  103 m3912 L26 ranger                            first (219.391, 7610, -1197, 0, 0, 100) dead [(264.1, 6787, -1311)]
 219.4  190 m3912 L26 ranger                            first (219.391, 7580, -754, 0, 0, 100) dead [(267.5, 6827, -1177)]
 219.7  206 m3912 L26 ranger                            first (219.657, 7762, -1505, 82, 0, 100) dead [(262.1, 6771, -1534)]
 222.1  101 m3912 L26 ranger                            first (222.106, 7767, -433, 84, 0, 100) dead [(274.5, 7236, -966), (318.7, 7236, -966)]
 222.3  194 m3884 L26 necroma                           first (222.335, 8026, -1182, 0, 0, 100) dead [(282.3, 7832, -1167), (317.8, 7832, -1167)]
 223.1  217 m3898 L26 monk                              first (223.118, 8028, -771, 0, 0, 100) dead [(288.5, 8028, -771), (319.8, 8028, -771)]
 283.8   92 m3905 L26 warrior                           first (283.762, 11199, -3261, 0, 0, 100) dead [(348.1, 9638, -4873)]
 283.8  243 m3905 L26 warrior                           first (283.762, 11213, -3350, 0, 0, 100) dead [(340.0, 9817, -4307)]
 283.8  244 m3898 L26 monk                              first (283.762, 11224, -3446, 0, 0, 100) dead [(352.9, 10663, -4399)]
 290.5  126 m3891 L26 element                           first (290.481, 11178, -4118, 0, 0, 100) dead [(342.2, 11000, -4687)]
 291.6  123 m4138 L30 warrior BOSS Bound Jaizhanju          first (291.644, 11268, -4170, 0, 0, 100) dead [(366.8, 10652, -4426)]
 293.1  124 m3891 L26 element                           first (293.096, 11374, -4125, 0, 0, 100) dead [(350.8, 10895, -4464)]
 294.7   66 m3912 L26 ranger                            first (294.686, 9990, -6514, 0, 0, 100) dead [(384.7, 10001, -6466)]
 294.7   71 m3884 L26 necroma                           first (294.686, 9829, -6515, 0, 0, 100) dead [(385.8, 9829, -6515)]
 294.7  102 m3898 L26 monk                              first (294.686, 11479, -3853, 0, 0, 100) dead [(374.0, 11442, -4070)]
 294.7  216 m3905 L26 warrior                           first (294.686, 9724, -6556, 0, 0, 100) dead [(389.1, 10151, -5783)]
 299.6  122 m3912 L26 ranger                            first (299.621, 10077, -6566, 0, 0, 100) dead [(389.5, 10054, -5891)]
 310.6   46 m3884 L26 necroma                           first (310.563, 3582, -9471, 0, 0, 100) dead [(690.8, 3554, -9352)]
 312.0  193 m4133 L30 assassi BOSS Bound Vizu               first (312.027, 3257, -9880, 0, 0, 100) dead [(641.5, 4076, -9410)]
 312.0  226 m3898 L26 monk                              first (312.027, 3460, -10053, 0, 0, 100) dead [(624.5, 3352, -9686)]
 315.3   82 m4221 L26 element                           first (315.343, 10179, -9480, 0, 0, 100) dead [(410.7, 10179, -9480)]
 316.8  209 m4221 L26 element                           first (316.792, 10566, -9462, 0, 0, 100) dead [(416.7, 10372, -9001)]
 316.8  233 m3920 L26 rituali                           first (316.792, 10327, -9730, 0, 0, 100) dead [(472.0, 9805, -9784)]
 317.4  104 m4269 L18 ranger                            first (317.365, 10327, -9730, 0, 0, 100) dead [(337.5, 10327, -9730), (375.4, 10327, -9730)]
 317.8   97 m3898 L26 monk                              first (317.766, 11573, -3891, 0, 0, 100) dead [(368.9, 10702, -4394)]
 318.0  235 m4221 L26 element                           first (318.038, 10946, -9460, 0, 0, 100) dead [(433.7, 10220, -9227)]
 318.7  118 m3912 L26 ranger                            first (318.682, 10704, -9732, 0, 0, 100) dead [(459.6, 9833, -9395)]
 318.9  116 m3877 L26 mesmer                            first (318.911, 12458, -6517, 0, 0, 100) dead [(454.6, 10745, -9126)]
 319.1   67 m3891 L26 element                           first (319.11, 12498, -6604, 0, 0, 100) dead [(475.3, 11195, -9014)]
 319.1  109 m3905 L26 warrior                           first (319.11, 12603, -6599, 0, 0, 100) dead [(440.9, 10046, -8636)]
 319.6   90 m3891 L26 element                           first (319.617, 12666, -6522, 0, 0, 100) dead [(447.6, 10906, -8845)]
 320.8   68 m4221 L26 element                           first (320.8, 11285, -9472, 0, 0, 100) dead [(451.1, 10128, -9265)]
 320.8  249 m4139 L30 ranger  BOSS Bound Zojun              first (320.8, 10720, -9891, 0, 0, 100) dead [(469.5, 9826, -9698), (578.3, 9826, -9698), (612.3, 9826, -9698), (683.6, 9826, -9698)]
 321.4  163 m4289 L13 ranger   Spirit of Famine         first (321.379, 10720, -9891, 0, 0, 100) dead [(473.4, 10720, -9891)]
 322.2  131 m3912 L26 ranger                            first (322.204, 11078, -9740, 0, 0, 100) dead [(443.9, 10297, -8983)]
 322.2  132 m3891 L26 element                           first (322.204, 12947, -2823, 0, 0, 100) dead [(358.7, 11037, -4412)]
 322.5  114 m3891 L26 element                           first (322.464, 12957, -2503, 0, 0, 100) dead [(356.5, 11037, -4412)]
 322.5  133 m3891 L26 element                           first (322.464, 12947, -2669, 0, 0, 100) dead [(360.1, 11037, -4412)]
 339.6  120 m4269 L18 ranger                            first (339.581, 10327, -9730, 0, 0, 100) dead [(375.4, 10327, -9730)]
 375.4  141 m4269 L18 ranger                            first (375.449, 10327, -9730, 0, 0, 100) dead [(381.5, 10327, -9730)]
 376.8   69 m3884 L26 necroma                           first (376.808, 11090, -10032, 0, 0, 100) dead [(461.2, 11023, -9286)]
 376.8  217 m3905 L26 warrior                           first (376.808, 10484, -10329, 0, 0, 100) dead [(423.3, 10215, -8565)]
 376.8  245 m3905 L26 warrior                           first (376.808, 10318, -10202, 0, 0, 100) dead [(418.8, 10228, -8534)]
 377.6  246 m3912 L26 ranger                            first (377.623, 10908, -10327, 0, 0, 100) dead [(436.4, 10004, -8867)]
 383.7  134 m4269 L18 ranger                            first (383.657, 10327, -9730, 0, 0, 100) dead [(404.0, 10327, -9730)]
 405.8  125 m4269 L18 ranger                            first (405.814, 10327, -9730, 0, 0, 100) dead [(426.0, 10327, -9730)]
 409.2  191 m4271 L18 ranger   Spirit of Life           first (409.201, 10327, -9730, 0, 0, 100) dead [(464.6, 10327, -9730)]
 428.6  242 m4269 L18 ranger                            first (428.57, 9805, -9784, 0, 0, 100) dead [(448.8, 9805, -9784)]
 451.1  164 m4269 L18 ranger                            first (451.099, 9805, -9784, 0, 0, 100) dead [(463.8, 9805, -9784)]
 470.9   66 m4271 L18 ranger                            first (470.902, 9805, -9784, 0, 0, 78) dead [(474.8, 9805, -9784)]
 480.5  122 m3891 L26 element                           first (480.488, 8114, -14757, 0, 0, 100) dead [(549.2, 8114, -14757)]
 480.8  252 m4221 L26 element                           first (480.772, 7558, -14678, 0, 0, 100) dead [(529.4, 8621, -14957), (562.7, 8621, -14957)]
 482.7  121 m3891 L26 element                           first (482.657, 8690, -15602, 0, 0, 100) dead [(522.0, 8910, -15154)]
 490.3   73 m3891 L26 element                           first (490.272, 9031, -15980, 0, 0, 100) dead [(535.6, 8524, -15224), (559.1, 8524, -15224)]
 491.5  119 m4140 L30 rituali BOSS Bound Kaolai             first (491.484, 8263, -15708, 0, 0, 100) dead [(560.5, 8566, -15310)]
 491.5  120 m3891 L26 element                           first (491.484, 8693, -15962, 0, 0, 100) dead [(538.9, 8531, -15376), (566.9, 8531, -15376)]
 491.9  142 m4277 L18 ranger   Spirit of Restoration    first (491.948, 8263, -15708, 0, 0, 100) dead [(522.1, 8263, -15708)]
 492.9   98 m3877 L26 mesmer                            first (492.894, 7837, -15610, 0, 0, 100) dead [(566.9, 8347, -15145)]
 493.2  206 m4269 L18 ranger                            first (493.242, 8263, -15708, 0, 0, 100) dead [(513.5, 8263, -15708)]
 493.9  139 m3891 L26 element                           first (493.912, 7833, -15967, 0, 0, 100) dead [(532.3, 8632, -14995), (553.8, 8632, -14995)]
 494.4  133 m3920 L26 rituali                           first (494.388, 8552, -16573, 0, 0, 100) dead [(541.4, 8596, -15080), (556.5, 8596, -15080)]
 494.5  255 m3877 L26 mesmer                            first (494.522, 7395, -15956, 0, 0, 100) dead [(534.3, 8498, -15043), (562.7, 8498, -15043)]
 495.1  110 m3898 L26 monk                              first (495.055, 8039, -16585, 0, 0, 100) dead [(515.8, 8511, -14974)]
 511.6  209 m4271 L18 ranger                            first (511.635, 8591, -15084, 0, 0, 100) dead [(515.4, 8591, -15084)]
 515.7   86 m4269 L18 ranger                            first (515.686, 8263, -15708, 0, 0, 100) dead [(535.6, 8263, -15708)]
 517.4  107 m4271 L18 ranger                            first (517.376, 8263, -15708, 0, 0, 100) dead [(569.2, 8263, -15708)]
 538.5   84 m4269 L18 ranger                            first (538.498, 8566, -15310, 0, 0, 100) dead [(544.8, 8566, -15310)]
 544.8  235 m4277 L18 ranger                            first (544.837, 8566, -15310, 0, 0, 100) dead [(549.2, 8566, -15310)]
 555.5  197 m4269 L18 ranger   Spirit of Recuperation   first (555.549, 8566, -15310, 0, 0, 32) dead [(559.1, 8566, -15310)]
 571.6  278 m3912 L26 ranger                            first (571.628, 4062, -11833, 0, 133, 100) dead [(593.2, 5239, -10597)]
 575.1  273 m3912 L26 ranger                            first (575.101, 5004, -10917, 0, 133, 100) dead [(713.4, 3549, -9351)]
 577.3  259 m4221 L26 element                           first (577.309, 3044, -11856, 0, 0, 100) dead None
 577.3  265 m4221 L26 element                           first (577.309, 5137, -9707, 0, 0, 100) dead [(600.4, 5137, -9707)]
 578.3  258 m4221 L26 element                           first (578.343, 2676, -11854, 0, 0, 100) dead None
 578.3  264 m4221 L26 element                           first (578.343, 5131, -9344, 0, 0, 100) dead [(603.7, 5583, -10013)]
 579.8  118 m3920 L26 rituali                           first (579.798, 2926, -10336, 0, 0, 100) dead [(719.0, 3711, -9357)]
 579.8  267 m3905 L26 warrior                           first (579.798, 3067, -10117, 0, 133, 100) dead [(649.9, 4417, -9441)]
 580.8   69 m4269 L18 ranger                            first (580.777, 2926, -10336, 0, 0, 100) dead [(581.3, 2926, -10336)]
 581.3  266 m3905 L26 warrior                           first (581.319, 3173, -9440, 0, 133, 100) dead [(617.0, 4522, -9385)]
 581.3  268 m3905 L26 warrior                           first (581.319, 2673, -9914, 0, 133, 100) dead [(723.5, 3449, -9419)]
 581.3  272 m3891 L26 element                           first (581.319, 3089, -9329, 0, 133, 100) dead [(633.4, 3566, -9117)]
 582.4  269 m3905 L26 warrior                           first (582.361, 2221, -9850, 0, 133, 100) dead [(686.7, 4685, -9441)]
 582.4  276 m3912 L26 ranger                            first (582.361, 4952, -7954, 0, 133, 100) dead [(606.4, 5218, -10144)]
 582.4  279 m3912 L26 ranger                            first (582.361, 1532, -11855, 0, 133, 100) dead [(691.8, 4812, -9447)]
 583.5  270 m3877 L26 mesmer                            first (583.506, 2248, -9305, 0, 133, 100) dead [(688.4, 3550, -9422)]
 583.5  271 m3891 L26 element                           first (583.506, 2652, -9035, 0, 133, 100) dead [(712.4, 3572, -9317)]
 585.4  274 m3912 L26 ranger                            first (585.368, 710, -10958, 0, 133, 100) dead [(717.7, 3537, -9350)]
 585.4  277 m3912 L26 ranger                            first (585.368, 3988, -7184, 0, 133, 100) dead [(710.6, 4351, -9359)]
 586.7  263 m4221 L26 element                           first (586.657, 2997, -7250, 0, 0, 100) dead None
 592.9  262 m4221 L26 element                           first (592.931, 2647, -7260, 0, 0, 100) dead None
 593.5  261 m4221 L26 element                           first (593.545, 614, -9705, 0, 0, 100) dead None
 594.0  275 m3912 L26 ranger                            first (594.04, 2434, -7047, 0, 133, 100) dead [(699.0, 4772, -9487)]
 602.7  260 m4221 L26 element                           first (602.679, 626, -9345, 0, 0, 100) dead None
 602.8  239 m4269 L18 ranger                            first (602.783, 2996, -9311, 0, 0, 100) dead [(623.1, 2996, -9311)]
 602.8  250 m4269 L18 ranger                            first (468.823, 9919, -8816, 0, 0, 100) dead [(603.4, 2996, -9311)]
 608.0  280 m3912 L26 ranger                            first (607.974, 508, -10749, 0, 133, 100) dead [(682.3, 4512, -9381)]
 623.3  117 m4271 L18 ranger                            first (623.322, 2946, -9293, 0, 0, 100) dead [(678.8, 2946, -9293)]
 623.3  126 m4271 L18 ranger                            first (623.322, 2946, -9293, 0, 0, 100) dead [(624.0, 2946, -9293)]
 624.5  151 m4269 L18 ranger                            first (624.533, 2946, -9293, 0, 0, 100) dead [(625.6, 2946, -9293)]
 625.6   74 m4269 L18 ranger                            first (625.64, 2946, -9293, 0, 0, 90) dead [(644.9, 2946, -9293)]
 646.2  253 m4269 L18 ranger                            first (646.157, 3133, -9335, 0, 0, 100) dead [(652.7, 3133, -9335)]
 654.0  241 m4269 L18 ranger                            first (654.008, 3324, -9342, 0, 0, 100) dead [(658.6, 3324, -9342)]
 664.6  113 m4269 L18 ranger                            first (664.557, 3376, -9350, 0, 0, 100) dead [(668.4, 3376, -9350)]
 672.7  158 m4269 L18 ranger                            first (672.707, 3324, -9342, 0, 0, 100) dead [(677.9, 3324, -9342)]
 691.5  131 m4269 L18 ranger                            first (691.509, 3707, -9356, 0, 0, 100) dead [(697.4, 3707, -9356)]
 702.8  233 m4269 L18 ranger                            first (702.812, 3568, -9355, 0, 0, 100) dead [(705.2, 3568, -9355)]
```
