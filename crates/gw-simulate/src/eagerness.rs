//! How eager foes are to use each skill.
//!
//! The wiki says for only a few skills when foes use them, and never how often. In recordings they did not take each one as soon as it was
//! ready: warriors used Endure Pain at a quarter of their chances, and rangers Escape at one of twelve.

/// By skill, how eager foes are to use it: below 1 the part of the times that they think of it when it is ready, and above how much more
/// often than another one they take it. Fitted to 21,000 recorded skills of foes on 24 maps until simulated ones began them as often. On
/// one half of the maps it came out like on the other. The first thing that a foe does in a fight goes by [`FIRST`].
///
/// Preparations and attunements are ready again long before they run out, so for them only the time after that counts. Then the next deed
/// of recorded foes was the same preparation in 60% of 60 cases, and Aura of Restoration or an attunement in 27% of 22. Counted from when
/// they were ready, it had been 0.02 to 0.23 for these three, and simulated foes went without them.
const EAGERNESS: [(u32, f32); 278] = [
    (348, 7.3),   // "Watch Yourself!"
    (1052, 0.94), // Accumulated Pain
    (257, 3.6),   // Aegis
    (174, 0.32),  // Aftershock
    (225, 1.5),   // Air Attunement
    (1246, 1.36), // Ancestors' Rage
    (85, 2.5),    // Animate Bone Minions
    (805, 1.82),  // Animate Vampiric Horror
    (435, 3.0),   // Apply Poison
    (842, 0.81),  // Arc Lightning
    (804, 0.04),  // Arcane Languor
    (1200, 4.0),  // Archer's Signet
    (1085, 2.14), // Ash Blast
    (771, 0.3),   // Aura of Displacement
    (180, 1.12),  // Aura of Restoration
    (905, 1.24),  // Auspicious Blow
    (334, 0.7),   // Axe Rake
    (28, 2.35),   // Backfire
    (272, 0.86),  // Balthazar's Aura
    (131, 0.21),  // Barbed Signet
    (458, 0.59),  // Barbed Trap
    (101, 1.54),  // Barbs
    (1236, 0.54), // Binding Chains
    (1068, 1.71), // Bitter Chill
    (941, 1.13),  // Blessed Light
    (1153, 0.03), // Blessing of the Kirin
    (973, 18.0),  // Blinding Powder
    (235, 0.03),  // Blurred Vision
    (947, 0.25),  // Brambles
    (1198, 0.26), // Broad Head Arrow
    (1258, 0.28), // Brutal Weapon
    (332, 0.51),  // Bull's Strike
    (403, 6.1),   // Called Shot
    (1225, 0.44), // Channeled Strike
    (144, 0.29),  // Chilblains
    (844, 1.1),   // Churning Earth
    (1215, 1.49), // Clamor of Souls
    (43, 3.2),    // Clumsiness
    (408, 0.41),  // Concussion Shot
    (182, 0.67),  // Conjure Flame
    (207, 0.74),  // Conjure Frost
    (859, 0.31),  // Conjure Nightmare
    (31, 0.87),   // Conjure Phantasm
    (914, 0.35),  // Consume Soul
    (54, 0.24),   // Crippling Anguish
    (1038, 20.0), // Crippling Dagger
    (1018, 0.24), // Critical Eye
    (57, 0.62),   // Cry of Frustration
    (806, 3.0),   // Cultist's Fervor
    (330, 2.03),  // Cyclone Axe
    (1029, 0.09), // Dark Apostasy
    (1043, 0.38), // Dash
    (775, 2.64),  // Death Blossom
    (104, 1.58),  // Death Nova
    (952, 1.26),  // Death's Charge
    (105, 2.05),  // Deathly Swarm
    (345, 1.59),  // Defensive Stance
    (812, 0.22),  // Defiant Was Xinrae
    (129, 0.04),  // Defile Flesh
    (1152, 2.28), // Demonic Agility
    (948, 0.92),  // Desperate Strike
    (920, 1.69),  // Destruction
    (402, 1.63),  // Determined Shot
    (355, 1.48),  // Devastating Hammer
    (923, 0.32),  // Disenchantment
    (337, 0.87),  // Dismember
    (1249, 1.92), // Displacement
    (340, 1.37),  // Disrupting Chop
    (1025, 3.3),  // Disrupting Stab
    (325, 1.81),  // Distracting Blow
    (30, 0.42),   // Diversion
    (246, 0.38),  // Divine Intervention
    (1091, 0.9),  // Double Dragon
    (907, 0.31),  // Dragon Slash
    (1086, 0.87), // Dragon's Stomp
    (68, 0.77),   // Drain Enchantment
    (311, 0.52),  // Draw Conditions
    (1224, 0.36), // Draw Spirit
    (1133, 2.87), // Drunken Blow
    (838, 0.87),  // Dwayna's Sorrow
    (74, 0.19),   // Echo
    (1126, 1.11), // Empathic Removal
    (347, 1.35),  // Endure Pain
    (118, 0.33),  // Enfeebling Blood
    (1079, 2.27), // Enfeebling Touch
    (993, 3.2),   // Enraged Smash
    (784, 1.52),  // Entangling Asp
    (448, 0.69),  // Escape
    (40, 1.35),   // Ether Feast
    (959, 0.85),  // Ethereal Light. Only below 75% of the health, so more often then
    (336, 3.1),   // Executioner's Strike
    (954, 1.29),  // Expel Hexes
    (990, 8.0),   // Expunge Enchantments
    (135, 0.42),  // Faintheartedness
    (841, 1.81),  // Fetid Ground
    (194, 1.84),  // Flare
    (1042, 0.8),  // Flashing Blades
    (791, 0.76),  // Flesh of My Flesh
    (909, 1.9),   // Focused Shot
    (780, 1.13),  // Fox Fangs
    (19, 0.31),   // Fragility
    (904, 1.15),  // Furious Axe
    (162, 0.69),  // Gale
    (766, 8.0),   // Gaze of Contempt
    (200, 1.69),  // Glyph of Lesser Energy
    (789, 1.47),  // Grasping Was Kuurong
    (288, 0.44),  // Healing Breeze
    (1118, 0.98), // Healing Burst
    (867, 0.73),  // Healing Light
    (274, 0.43),  // Healing Seed
    (1, 8.0),     // Healing Signet
    (313, 0.77),  // Healing Touch
    (958, 2.89),  // Healing Whisper
    (1032, 1.33), // Heart of Shadow
    (1117, 0.41), // Heaven's Delight
    (10, 8.0),    // Hex Breaker
    (391, 1.65),  // Hunter's Shot
    (214, 1.3),   // Ice Spear
    (211, 0.42),  // Ice Spikes
    (903, 8.0),   // Icy Prism
    (899, 0.58),  // Images of Remorse
    (76, 0.53),   // Imagined Burden
    (191, 8.0),   // Immolate
    (183, 0.33),  // Inferno
    (292, 9.4),   // Infuse Health
    (786, 0.27),  // Iron Palm
    (782, 1.46),  // Jagged Strike
    (1135, 4.8),  // Jaizhenju Strike
    (763, 0.14),  // Jaundiced Gaze
    (1021, 3.4),  // Jungle Strike
    (1119, 1.48), // Karei's Healing Circle
    (433, 3.7),   // Kindle Arrows
    (1056, 0.28), // Kitah's Burden
    (961, 0.12),  // Lacerate
    (849, 7.5),   // Lacerating Chop
    (824, 1.39),  // Lava Arrows
    (1251, 1.25), // Life
    (562, 0.56),  // Lightning Orb
    (232, 0.55),  // Lightning Touch
    (142, 0.27),  // Lingering Curse
    (1030, 0.97), // Locust's Fury
    (215, 1.59),  // Maelstrom
    (908, 1.75),  // Marauder's Shot
    (853, 2.09),  // Melandru's Shot
    (290, 0.48),  // Mending
    (185, 2.4),   // Mind Burn
    (49, 0.36),   // Mind Wrack
    (1197, 1.53), // Needling Shot
    (795, 1.1),   // Nightmare Weapon
    (219, 4.4),   // Obsidian Flame
    (218, 1.46),  // Obsidian Flesh
    (864, 0.47),  // Oppressive Gaze
    (863, 0.49),  // Order of Apostasy
    (281, 2.18),  // Orison of Healing
    (898, 0.61),  // Overload
    (1247, 0.18), // Pain
    (1237, 20.0), // Painful Bond
    (99, 0.58),   // Parasitic Bond
    (154, 0.75),  // Plague Touch
    (25, 0.2),    // Power Drain
    (803, 3.6),   // Power Leech
    (931, 0.37),  // Power Return
    (394, 0.59),  // Power Shot
    (400, 0.92),  // Precision Shot
    (831, 0.31),  // Primal Rage
    (295, 12.0),  // Purge Signet
    (397, 0.79),  // Quick Shot
    (892, 1.23),  // Quivering Blade
    (830, 3.0),   // Ray of Judgment
    (981, 6.0),   // Recuperation
    (1055, 0.6),  // Recurring Insecurity
    (873, 0.14),  // Resurrect (monster skill)
    (248, 0.07),  // Retribution
    (307, 1.92),  // Reversal of Fortune
    (848, 1.15),  // Reverse Hex
    (836, 0.22),  // Ride the Lightning
    (137, 6.7),   // Rigor Mortis
    (935, 1.31),  // Rising Bile
    (1217, 20.0), // Ritual Lord
    (106, 0.31),  // Rotting Flesh
    (204, 0.75),  // Rust
    (1201, 0.26), // Savage Pounce
    (426, 0.65),  // Savage Shot
    (815, 12.0),  // Scorpion Wire
    (1088, 0.22), // Second Wind
    (893, 1.36),  // Seeking Arrows
    (386, 1.07),  // Seeking Blade
    (826, 1.02),  // Shadow Form
    (814, 3.0),   // Shadow Refuge
    (928, 0.93),  // Shadow Shroud
    (871, 0.46),  // Shadowsong
    (900, 0.02),  // Shared Burden
    (69, 1.22),   // Shatter Enchantment
    (67, 0.32),   // Shatter Hex
    (809, 0.72),  // Shatterstone
    (885, 1.54),  // Shield Guardian
    (261, 0.62),  // Shield of Regeneration
    (299, 1.43),  // Shielding Hands
    (937, 1.54),  // Shockwave
    (1146, 2.79), // Shove
    (1031, 0.5),  // Shroud of Distress
    (293, 0.33),  // Signet of Devotion
    (860, 0.62),  // Signet of Disruption
    (294, 1.45),  // Signet of Judgment
    (1269, 0.84), // Signet of Rage
    (887, 2.17),  // Signet of Rejuvenation
    (944, 0.13),  // Signet of Strength
    (951, 0.86),  // Siphon Speed
    (827, 5.8),   // Siphon Strength
    (1084, 2.18), // Sliver Armor
    (854, 0.79),  // Snare
    (1151, 8.9),  // Song of the Mists
    (1266, 0.48), // Soothing
    (1233, 0.84), // Soothing Memories
    (901, 0.37),  // Soul Bind
    (96, 0.75),   // Soul Feast
    (273, 0.16),  // Spell Breaker
    (957, 0.86),  // Spell Shield
    (461, 0.62),  // Spike Trap
    (1114, 0.72), // Spirit Bond
    (919, 0.53),  // Spirit Burn
    (915, 0.28),  // Spirit Light
    (910, 0.97),  // Spirit Rift
    (66, 0.28),   // Spirit Shackles
    (962, 2.83),  // Spirit Transfer
    (792, 0.41),  // Splinter Weapon
    (1066, 0.73), // Spoil Victor
    (360, 1.24),  // Staggering Blow
    (1095, 2.23), // Star Burst
    (880, 0.25),  // Stolen Speed
    (455, 0.49),  // Storm Chaser
    (108, 0.33),  // Suffering
    (1191, 1.29), // Sundering Attack
    (341, 3.0),   // Swift Chop
    (1069, 0.2),  // Taste of Pain
    (1099, 9.4),  // Teinai's Crystals
    (1097, 1.33), // Teinai's Prison
    (1081, 4.8),  // Teinai's Wind
    (324, 1.15),  // Thrill of Victory
    (424, 9.8),   // Throw Dirt
    (913, 0.55),  // Tranquil Was Tanasen
    (1213, 0.45), // Tranquility
    (946, 0.23),  // Trapper's Focus
    (992, 1.22),  // Triple Chop
    (446, 2.33),  // Troll Unguent
    (776, 1.57),  // Twisting Fangs
    (110, 0.82),  // Unholy Feast
    (911, 0.55),  // Union
    (934, 1.4),   // Unnatural Signet
    (783, 1.38),  // Unsuspecting Strike
    (1077, 1.14), // Vampiric Bite
    (153, 1.84),  // Vampiric Gaze
    (819, 0.41),  // Vampiric Spirit
    (1075, 0.99), // Vampiric Swarm
    (866, 0.89),  // Vapor Blade
    (790, 10.7),  // Vengeful Was Khanhei
    (964, 1.6),   // Vengeful Weapon
    (828, 0.68),  // Vile Miasma
    (155, 0.1),   // Vile Touch
    (1211, 0.73), // Viper's Nest
    (764, 8.0),   // Wail of Doom
    (794, 8.0),   // Wailing Weapon
    (1255, 0.14), // Wanderlust
    (177, 8.0),   // Ward Against Foes
    (938, 0.21),  // Ward of Stability
    (208, 1.15),  // Water Attunement
    (159, 1.97),  // Weaken Armor
    (822, 0.29),  // Weaken Knees
    (1268, 0.69), // Weapon of Quickening
    (793, 0.87),  // Weapon of Warding
    (92, 0.07),   // Well of Blood
    (818, 0.76),  // Well of Weariness. 28 of 37 with nothing in its way
    (94, 0.39),   // Well of the Profane
    (1265, 0.27), // Wielder's Boon
    (321, 1.77),  // Wild Blow
    (1022, 0.97), // Wild Strike
    (282, 0.42),  // Word of Healing
    (1137, 2.32), // Yeti Smash
];

/// How much more often than an attack each skill is the first thing that a foe does in a fight. Foes choose that differently from what they
/// do later: 70 of 74 recorded ones began with Signet of Strength, and later it was one of a hundred of their skills. Of the wiki only
/// https://wiki.guildwars.com/wiki/Terrorweb_Dryder says how foes begin. Fitted to 3,200 recorded fights on 20 maps; on one half of the
/// maps it came out like on the other, with a correlation of 0.81 over 191 skills.
const FIRST: [(u32, f32); 225] = [
    (891, 0.5),   // "None Shall Pass!"
    (348, 4.6),   // "Watch Yourself!"
    (1052, 0.22), // Accumulated Pain
    (257, 1.64),  // Aegis
    (174, 0.2),   // Aftershock
    (225, 0.57),  // Air Attunement
    (1246, 1.22), // Ancestors' Rage
    (85, 0.37),   // Animate Bone Minions
    (805, 0.09),  // Animate Vampiric Horror
    (435, 0.32),  // Apply Poison
    (842, 0.39),  // Arc Lightning
    (1200, 3.9),  // Archer's Signet
    (771, 3.6),   // Aura of Displacement
    (180, 0.19),  // Aura of Restoration
    (905, 0.11),  // Auspicious Blow
    (334, 0.04),  // Axe Rake
    (272, 0.36),  // Balthazar's Aura
    (131, 1.07),  // Barbed Signet
    (458, 0.49),  // Barbed Trap
    (101, 9.6),   // Barbs
    (1236, 1.21), // Binding Chains
    (1068, 2.65), // Bitter Chill
    (973, 0.16),  // Blinding Powder
    (1076, 2.7),  // Blood Drinker
    (947, 0.05),  // Brambles
    (1094, 2.42), // Breath of Fire
    (1198, 3.4),  // Broad Head Arrow
    (1258, 0.47), // Brutal Weapon
    (332, 1.0),   // Bull's Strike
    (403, 9.7),   // Called Shot
    (1225, 2.63), // Channeled Strike
    (144, 1.08),  // Chilblains
    (43, 1.74),   // Clumsiness
    (408, 1.19),  // Concussion Shot
    (182, 1.67),  // Conjure Flame
    (207, 0.64),  // Conjure Frost
    (859, 2.23),  // Conjure Nightmare
    (914, 0.53),  // Consume Soul
    (54, 1.05),   // Crippling Anguish
    (1038, 16.6), // Crippling Dagger
    (1018, 27.0), // Critical Eye
    (57, 1.49),   // Cry of Frustration
    (806, 1.19),  // Cultist's Fervor
    (330, 2.24),  // Cyclone Axe
    (1029, 0.37), // Dark Apostasy
    (1043, 19.9), // Dash
    (775, 0.04),  // Death Blossom
    (104, 6.7),   // Death Nova
    (952, 22.0),  // Death's Charge
    (105, 5.4),   // Deathly Swarm
    (812, 0.1),   // Defiant Was Xinrae
    (129, 0.16),  // Defile Flesh
    (1152, 7.4),  // Demonic Agility
    (948, 3.7),   // Desperate Strike
    (920, 2.81),  // Destruction
    (355, 0.03),  // Devastating Hammer
    (923, 0.58),  // Disenchantment
    (337, 0.04),  // Dismember
    (1249, 7.3),  // Displacement
    (340, 0.04),  // Disrupting Chop
    (1025, 0.89), // Disrupting Stab
    (325, 0.87),  // Distracting Blow
    (30, 1.02),   // Diversion
    (246, 0.14),  // Divine Intervention
    (1091, 0.24), // Double Dragon
    (907, 0.78),  // Dragon Slash
    (1086, 0.52), // Dragon's Stomp
    (68, 0.3),    // Drain Enchantment
    (311, 0.21),  // Draw Conditions
    (1224, 0.31), // Draw Spirit
    (1133, 12.1), // Drunken Blow
    (838, 0.46),  // Dwayna's Sorrow
    (347, 2.24),  // Endure Pain
    (39, 1.16),   // Energy Surge
    (1079, 0.58), // Enfeebling Touch
    (993, 10.8),  // Enraged Smash
    (784, 0.39),  // Entangling Asp
    (448, 0.08),  // Escape
    (40, 0.21),   // Ether Feast
    (959, 1.28),  // Ethereal Light
    (336, 0.04),  // Executioner's Strike
    (954, 1.51),  // Expel Hexes
    (990, 0.34),  // Expunge Enchantments
    (135, 3.3),   // Faintheartedness
    (841, 5.7),   // Fetid Ground
    (850, 0.17),  // Fierce Blow
    (194, 1.45),  // Flare
    (1042, 19.6), // Flashing Blades
    (791, 0.27),  // Flesh of My Flesh
    (909, 2.58),  // Focused Shot
    (780, 0.01),  // Fox Fangs
    (19, 0.8),    // Fragility
    (904, 1.75),  // Furious Axe
    (162, 3.7),   // Gale
    (766, 12.4),  // Gaze of Contempt
    (789, 0.37),  // Grasping Was Kuurong
    (288, 0.13),  // Healing Breeze
    (1118, 0.9),  // Healing Burst
    (867, 0.13),  // Healing Light
    (274, 0.22),  // Healing Seed
    (1, 4.3),     // Healing Signet
    (313, 0.04),  // Healing Touch
    (1032, 0.32), // Heart of Shadow
    (1117, 0.7),  // Heaven's Delight
    (10, 0.27),   // Hex Breaker
    (391, 3.9),   // Hunter's Shot
    (214, 0.7),   // Ice Spear
    (211, 0.07),  // Ice Spikes
    (899, 0.99),  // Images of Remorse
    (76, 1.58),   // Imagined Burden
    (183, 0.72),  // Inferno
    (292, 4.8),   // Infuse Health
    (782, 3.2),   // Jagged Strike
    (1135, 14.9), // Jaizhenju Strike
    (763, 1.74),  // Jaundiced Gaze
    (1021, 0.01), // Jungle Strike
    (433, 0.59),  // Kindle Arrows
    (1056, 1.03), // Kitah's Burden
    (961, 0.33),  // Lacerate
    (849, 0.17),  // Lacerating Chop
    (824, 0.48),  // Lava Arrows
    (1023, 1.34), // Leaping Mantis Sting
    (1251, 2.87), // Life
    (241, 40.6),  // Life Bond
    (229, 0.31),  // Lightning Orb
    (232, 0.5),   // Lightning Touch
    (1030, 4.9),  // Locust's Fury
    (215, 3.4),   // Maelstrom
    (908, 0.73),  // Marauder's Shot
    (853, 3.3),   // Melandru's Shot
    (290, 0.25),  // Mending
    (185, 2.04),  // Mind Burn
    (795, 42.1),  // Nightmare Weapon
    (863, 1.82),  // Order of Apostasy
    (281, 7.0),   // Orison of Healing
    (898, 0.42),  // Overload
    (1247, 4.1),  // Pain
    (99, 14.5),   // Parasitic Bond
    (154, 0.72),  // Plague Touch
    (803, 0.78),  // Power Leech
    (931, 0.17),  // Power Return
    (400, 4.5),   // Precision Shot
    (831, 0.06),  // Primal Rage
    (397, 2.82),  // Quick Shot
    (892, 0.31),  // Quivering Blade
    (830, 1.19),  // Ray of Judgment
    (981, 2.79),  // Recuperation
    (873, 0.34),  // Resurrect (monster skill)
    (248, 1.28),  // Retribution
    (307, 0.7),   // Reversal of Fortune
    (836, 0.23),  // Ride the Lightning
    (137, 8.3),   // Rigor Mortis
    (935, 0.57),  // Rising Bile
    (1217, 84.0), // Ritual Lord
    (815, 91.0),  // Scorpion Wire
    (1088, 0.14), // Second Wind
    (893, 0.9),   // Seeking Arrows
    (386, 6.4),   // Seeking Blade
    (826, 0.02),  // Shadow Form
    (814, 5.0),   // Shadow Refuge
    (928, 6.6),   // Shadow Shroud
    (69, 0.39),   // Shatter Enchantment
    (67, 0.04),   // Shatter Hex
    (809, 1.04),  // Shatterstone
    (261, 0.23),  // Shield of Regeneration
    (1146, 5.2),  // Shove
    (293, 0.07),  // Signet of Devotion
    (860, 0.17),  // Signet of Disruption
    (294, 5.2),   // Signet of Judgment
    (1269, 5.6),  // Signet of Rage
    (887, 1.43),  // Signet of Rejuvenation
    (944, 188.0), // Signet of Strength
    (951, 9.6),   // Siphon Speed
    (827, 17.9),  // Siphon Strength
    (854, 1.42),  // Snare
    (1151, 16.4), // Song of the Mists
    (1266, 2.66), // Soothing
    (1233, 1.59), // Soothing Memories
    (96, 0.39),   // Soul Feast
    (1130, 1.53), // Spear of Light
    (461, 0.99),  // Spike Trap
    (919, 2.11),  // Spirit Burn
    (915, 1.92),  // Spirit Light
    (910, 1.38),  // Spirit Rift
    (962, 0.03),  // Spirit Transfer
    (1066, 0.86), // Spoil Victor
    (360, 0.22),  // Staggering Blow
    (1095, 0.14), // Star Burst
    (880, 0.39),  // Stolen Speed
    (455, 0.18),  // Storm Chaser
    (1191, 2.65), // Sundering Attack
    (341, 3.5),   // Swift Chop
    (1097, 0.35), // Teinai's Prison
    (1081, 11.3), // Teinai's Wind
    (324, 9.6),   // Thrill of Victory
    (424, 1.04),  // Throw Dirt
    (913, 2.94),  // Tranquil Was Tanasen
    (992, 4.2),   // Triple Chop
    (446, 0.74),  // Troll Unguent
    (776, 0.04),  // Twisting Fangs
    (110, 1.12),  // Unholy Feast
    (934, 1.75),  // Unnatural Signet
    (783, 1.5),   // Unsuspecting Strike
    (1077, 2.01), // Vampiric Bite
    (153, 0.47),  // Vampiric Gaze
    (1075, 2.59), // Vampiric Swarm
    (866, 0.53),  // Vapor Blade
    (790, 0.32),  // Vengeful Was Khanhei
    (828, 1.76),  // Vile Miasma
    (155, 0.15),  // Vile Touch
    (1211, 1.57), // Viper's Nest
    (764, 7.7),   // Wail of Doom
    (794, 33.9),  // Wailing Weapon
    (1255, 3.9),  // Wanderlust
    (177, 0.23),  // Ward Against Foes
    (208, 1.34),  // Water Attunement
    (159, 2.23),  // Weaken Armor
    (822, 13.9),  // Weaken Knees
    (1268, 60.0), // Weapon of Quickening
    (793, 5.2),   // Weapon of Warding
    (92, 0.04),   // Well of Blood
    (818, 3.2),   // Well of Weariness, see above
    (321, 1.38),  // Wild Blow
    (1022, 0.01), // Wild Strike
    (1137, 0.05), // Yeti Smash
];

/// The same for all other skills, by their type.
const FIRST_OF_TYPE: [(&str, f32); 27] = [
    ("binding ritual", 2.04),
    ("weapon spell", 9.4),
    ("pet attack", 3.8),
    ("sword attack", 2.2),
    ("bow attack", 2.82),
    ("lead attack", 2.22),
    ("skill", 4.9),
    ("melee attack", 3.5),
    ("preparation", 0.55),
    ("glyph", 2.01),
    ("hex spell", 1.85),
    ("signet", 1.76),
    ("item spell", 0.43),
    ("shout", 2.41),
    ("trap", 1.02),
    ("stance", 0.65),
    ("spell", 0.81),
    ("touch skill", 0.67),
    ("enchantment spell", 0.69),
    ("axe attack", 0.27),
    ("nature ritual", 0.27),
    ("hammer attack", 0.2),
    ("touch spell", 0.15),
    ("ward spell", 0.09),
    ("dual attack", 0.05),
    ("well spell", 0.03),
    ("off-hand attack", 0.03),
];
/// Terrorweb Dryders "usually begin combat with their Meteor Showers", https://wiki.guildwars.com/wiki/Terrorweb_Dryder
const METEOR_SHOWER: (u32, f32) = (192, 8.0);

/// 1 for a skill that nobody has recorded often enough.
pub fn of(skill: u32) -> f32 {
    let its = EAGERNESS.iter().find(|(id, _)| *id == skill);
    its.map_or(1.0, |(_, often)| *often)
}

/// How much more often than with an attack foes begin a fight with it.
pub fn first(skill: u32, kind: &str) -> f32 {
    if skill == METEOR_SHOWER.0 {
        return METEOR_SHOWER.1;
    }
    let its = FIRST.iter().find(|(id, _)| *id == skill);
    let like_it = FIRST_OF_TYPE.iter().find(|(of, _)| *of == kind);
    its.map(|(_, often)| *often)
        .or(like_it.map(|(_, often)| *often))
        .unwrap_or(1.0)
}
