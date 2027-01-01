//! How eager foes are to use each skill.
//!
//! The wiki says for only a few skills when foes use them, and never how often. In recordings they did not take each one as soon as it was
//! ready: warriors used Endure Pain at a quarter of their chances, and rangers Escape at one of twelve.

/// By skill, how eager foes are to use it: below 1 the part of the times that they think of it when it is ready, and above how much more
/// often than another one they take it. Fitted to 18,700 recorded skills of foes on 27 maps until simulated ones began them as often. With
/// 24 maps it came out on one half of them like on the other. The first thing that a foe does in a fight goes by [`FIRST`].
///
/// Preparations and attunements are ready again long before they run out, so for them only the time after that counts. Then the next deed
/// of recorded foes was the same preparation in 60% of 60 cases, and Aura of Restoration or an attunement in 27% of 22. Counted from when
/// they were ready, it had been 0.02 to 0.23 for these three, and simulated foes went without them.
const EAGERNESS: [(u32, f32); 335] = [
    (1052, 0.46), // Accumulated Pain
    (257, 4.4),   // Aegis
    (174, 0.35),  // Aftershock
    (225, 3.28),  // Air Attunement
    (1246, 1.36), // Ancestors' Rage
    (84, 0.54),   // Animate Bone Fiend
    (85, 2.5),    // Animate Bone Minions
    (805, 1.82),  // Animate Vampiric Horror
    (435, 3.0),   // Apply Poison
    (842, 0.19),  // Arc Lightning
    (36, 0.65),   // Arcane Conundrum
    (804, 0.03),  // Arcane Languor
    (1200, 4.0),  // Archer's Signet
    (1085, 1.69), // Ash Blast
    (771, 0.22),  // Aura of Displacement
    (180, 0.9),   // Aura of Restoration
    (905, 1.24),  // Auspicious Blow
    (334, 0.89),  // Axe Rake
    (28, 0.17),   // Backfire
    (272, 0.86),  // Balthazar's Aura
    (296, 5.7),   // Bane Signet
    (252, 1.48),  // Banish
    (131, 0.14),  // Barbed Signet
    (458, 0.72),  // Barbed Trap
    (101, 0.31),  // Barbs
    (825, 2.51),  // Bed of Coals
    (1236, 0.54), // Binding Chains
    (1068, 0.77), // Bitter Chill
    (941, 1.13),  // Blessed Light
    (1153, 0.03), // Blessing of the Kirin
    (973, 52.5),  // Blinding Powder
    (1076, 0.25), // Blood Drinker
    (1253, 3.51), // Bloodsong
    (235, 0.03),  // Blurred Vision
    (947, 0.44),  // Brambles
    (1094, 0.52), // Breath of Fire
    (1198, 0.33), // Broad Head Arrow
    (1258, 0.54), // Brutal Weapon
    (332, 1.27),  // Bull's Strike
    (823, 2.24),  // Burning Speed
    (403, 6.1),   // Called Shot
    (1225, 0.44), // Channeled Strike
    (144, 0.11),  // Chilblains
    (844, 0.78),  // Churning Earth
    (1215, 1.49), // Clamor of Souls
    (43, 0.85),   // Clumsiness
    (408, 0.64),  // Concussion Shot
    (182, 0.67),  // Conjure Flame
    (207, 0.74),  // Conjure Frost
    (859, 0.17),  // Conjure Nightmare
    (31, 0.17),   // Conjure Phantasm
    (914, 0.26),  // Consume Soul
    (357, 2.81),  // Counter Blow
    (54, 0.16),   // Crippling Anguish
    (1038, 49.9), // Crippling Dagger
    (1018, 0.24), // Critical Eye
    (57, 0.39),   // Cry of Frustration
    (806, 0.41),  // Cultist's Fervor
    (330, 2.03),  // Cyclone Axe
    (858, 1.23),  // Dancing Daggers
    (1029, 0.12), // Dark Apostasy
    (1043, 0.38), // Dash
    (775, 4.68),  // Death Blossom
    (104, 1.58),  // Death Nova
    (952, 1.26),  // Death's Charge
    (105, 0.44),  // Deathly Swarm
    (234, 0.79),  // Deep Freeze
    (345, 1.59),  // Defensive Stance
    (812, 0.17),  // Defiant Was Xinrae
    (129, 0.02),  // Defile Flesh
    (1152, 3.56), // Demonic Agility
    (948, 0.92),  // Desperate Strike
    (920, 1.26),  // Destruction
    (402, 2.94),  // Determined Shot
    (355, 1.48),  // Devastating Hammer
    (923, 0.23),  // Disenchantment
    (337, 1.4),   // Dismember
    (1249, 6.76), // Displacement
    (340, 2.26),  // Disrupting Chop
    (1025, 3.3),  // Disrupting Stab
    (921, 7.18),  // Dissonance
    (325, 1.81),  // Distracting Blow
    (30, 0.07),   // Diversion
    (284, 2.91),  // Divine Boon
    (246, 0.85),  // Divine Intervention
    (1091, 0.9),  // Double Dragon
    (907, 0.6),   // Dragon Slash
    (1086, 0.44), // Dragon's Stomp
    (68, 0.34),   // Drain Enchantment
    (311, 0.52),  // Draw Conditions
    (1224, 0.36), // Draw Spirit
    (1133, 2.87), // Drunken Blow
    (838, 0.87),  // Dwayna's Sorrow
    (74, 0.34),   // Echo
    (1126, 0.58), // Empathic Removal
    (347, 1.35),  // Endure Pain
    (79, 0.59),   // Energy Drain
    (39, 0.43),   // Energy Surge
    (118, 0.33),  // Enfeebling Blood
    (1079, 4.59), // Enfeebling Touch
    (993, 2.54),  // Enraged Smash
    (784, 8.2),   // Entangling Asp
    (448, 0.69),  // Escape
    (40, 0.68),   // Ether Feast
    (959, 0.39),  // Ethereal Light. Only below 75% of the health, so more often then
    (336, 10.5),  // Executioner's Strike
    (954, 1.29),  // Expel Hexes
    (1229, 2.11), // Explosive Growth
    (990, 16.9),  // Expunge Enchantments
    (135, 0.08),  // Faintheartedness
    (997, 0.57),  // Famine
    (841, 1.27),  // Fetid Ground
    (850, 2.18),  // Fierce Blow
    (194, 1.84),  // Flare
    (1042, 0.8),  // Flashing Blades
    (791, 0.76),  // Flesh of My Flesh
    (909, 1.9),   // Focused Shot
    (889, 1.6),   // Forceful Blow
    (780, 1.59),  // Fox Fangs
    (19, 0.17),   // Fragility
    (1261, 0.28), // Frigid Armor
    (212, 15.3),  // Frozen Burst
    (904, 1.15),  // Furious Axe
    (162, 0.69),  // Gale
    (766, 1.74),  // Gaze of Contempt
    (200, 1.12),  // Glyph of Lesser Energy
    (1026, 2.07), // Golden Lotus Strike
    (789, 0.89),  // Grasping Was Kuurong
    (258, 0.49),  // Guardian
    (843, 0.59),  // Gust
    (320, 0.78),  // Hamstring
    (1195, 0.59), // Heal as One
    (288, 0.34),  // Healing Breeze
    (1118, 0.63), // Healing Burst
    (867, 0.93),  // Healing Light
    (274, 0.29),  // Healing Seed
    (1, 8.0),     // Healing Signet
    (313, 0.95),  // Healing Touch
    (958, 1.77),  // Healing Whisper
    (1032, 1.33), // Heart of Shadow
    (1117, 0.15), // Heaven's Delight
    (10, 8.0),    // Hex Breaker
    (249, 2.12),  // Holy Wrath
    (777, 4.08),  // Horns of the Ox
    (391, 1.65),  // Hunter's Shot
    (214, 0.93),  // Ice Spear
    (211, 0.59),  // Ice Spikes
    (903, 8.0),   // Icy Prism
    (879, 0.57),  // Illusion of Pain
    (899, 0.32),  // Images of Remorse
    (76, 0.53),   // Imagined Burden
    (191, 8.0),   // Immolate
    (183, 0.2),   // Inferno
    (292, 36.1),  // Infuse Health
    (786, 1.0),   // Iron Palm
    (356, 1.76),  // Irresistible Blow
    (782, 2.34),  // Jagged Strike
    (1135, 11.4), // Jaizhenju Strike
    (763, 0.08),  // Jaundiced Gaze
    (1021, 4.16), // Jungle Strike
    (1119, 1.09), // Karei's Healing Circle
    (433, 6.38),  // Kindle Arrows
    (1056, 0.18), // Kitah's Burden
    (961, 0.61),  // Lacerate
    (849, 12.8),  // Lacerating Chop
    (824, 1.1),   // Lava Arrows
    (1134, 1.4),  // Leviathan's Sweep
    (1251, 0.98), // Life
    (109, 0.48),  // Life Siphon
    (562, 0.26),  // Lightning Orb
    (232, 0.41),  // Lightning Touch
    (142, 0.07),  // Lingering Curse
    (1030, 1.34), // Locust's Fury
    (215, 1.59),  // Maelstrom
    (2083, 2.05), // Mandragor's Charge
    (974, 1.33),  // Mantis Touch
    (908, 2.31),  // Marauder's Shot
    (298, 0.47),  // Martyr
    (853, 2.09),  // Melandru's Shot
    (290, 0.39),  // Mending
    (185, 0.82),  // Mind Burn
    (209, 0.45),  // Mind Freeze
    (49, 0.36),   // Mind Wrack
    (1503, 2.03), // Mystic Vigor
    (1197, 1.51), // Needling Shot
    (795, 1.1),   // Nightmare Weapon
    (219, 2.21),  // Obsidian Flame
    (218, 7.04),  // Obsidian Flesh
    (864, 0.11),  // Oppressive Gaze
    (863, 1.17),  // Order of Apostasy
    (281, 1.74),  // Orison of Healing
    (898, 0.46),  // Overload
    (1247, 0.18), // Pain
    (1237, 20.0), // Painful Bond
    (99, 0.21),   // Parasitic Bond
    (398, 4.97),  // Penetrating Attack
    (154, 0.75),  // Plague Touch
    (322, 1.7),   // Power Attack
    (25, 0.25),   // Power Drain
    (803, 3.6),   // Power Leech
    (931, 0.37),  // Power Return
    (394, 1.75),  // Power Shot
    (400, 0.92),  // Precision Shot
    (831, 0.31),  // Primal Rage
    (1053, 0.69), // Psychic Distraction
    (295, 12.0),  // Purge Signet
    (397, 0.79),  // Quick Shot
    (1473, 0.76), // Quicksand
    (892, 1.23),  // Quivering Blade
    (830, 3.0),   // Ray of Judgment
    (1486, 1.76), // Reap Impurities
    (981, 1.48),  // Recuperation
    (1055, 0.6),  // Recurring Insecurity
    (963, 0.45),  // Restoration
    (873, 0.1),   // Resurrect (monster skill)
    (248, 0.03),  // Retribution
    (1400, 2.55), // Reversal of Damage
    (307, 1.92),  // Reversal of Fortune
    (848, 0.92),  // Reverse Hex
    (836, 0.16),  // Ride the Lightning
    (137, 2.04),  // Rigor Mortis
    (935, 0.46),  // Rising Bile
    (1217, 20.0), // Ritual Lord
    (106, 0.17),  // Rotting Flesh
    (204, 0.53),  // Rust
    (1201, 0.06), // Savage Pounce
    (426, 0.65),  // Savage Shot
    (390, 0.54),  // Savage Slash
    (815, 20.7),  // Scorpion Wire
    (1088, 0.14), // Second Wind
    (893, 2.95),  // Seeking Arrows
    (386, 1.07),  // Seeking Blade
    (382, 0.17),  // Sever Artery
    (826, 3.21),  // Shadow Form
    (814, 3.67),  // Shadow Refuge
    (928, 0.93),  // Shadow Shroud
    (871, 0.1),   // Shadowsong
    (900, 0.01),  // Shared Burden
    (69, 0.26),   // Shatter Enchantment
    (67, 0.36),   // Shatter Hex
    (809, 0.29),  // Shatterstone
    (885, 1.24),  // Shield Guardian
    (261, 0.62),  // Shield of Regeneration
    (299, 2.92),  // Shielding Hands
    (1082, 0.33), // Shock Arrow
    (937, 1.26),  // Shockwave
    (1146, 2.79), // Shove
    (1031, 0.5),  // Shroud of Distress
    (293, 0.49),  // Signet of Devotion
    (860, 0.44),  // Signet of Disruption
    (294, 0.72),  // Signet of Judgment
    (1269, 0.84), // Signet of Rage
    (887, 1.72),  // Signet of Rejuvenation
    (944, 0.86),  // Signet of Strength
    (951, 0.66),  // Siphon Speed
    (827, 7.16),  // Siphon Strength
    (1084, 8.54), // Sliver Armor
    (1090, 0.57), // Smoldering Embers
    (854, 0.61),  // Snare
    (1151, 8.9),  // Song of the Mists
    (1266, 0.29), // Soothing
    (1233, 0.67), // Soothing Memories
    (901, 0.21),  // Soul Bind
    (96, 0.55),   // Soul Feast
    (273, 0.13),  // Spell Breaker
    (957, 1.26),  // Spell Shield
    (461, 0.62),  // Spike Trap
    (1114, 0.97), // Spirit Bond
    (919, 0.53),  // Spirit Burn
    (915, 0.42),  // Spirit Light
    (910, 0.97),  // Spirit Rift
    (66, 0.17),   // Spirit Shackles
    (962, 2.83),  // Spirit Transfer
    (792, 0.41),  // Splinter Weapon
    (1066, 0.34), // Spoil Victor
    (360, 1.24),  // Staggering Blow
    (1095, 4.74), // Star Burst
    (880, 0.14),  // Stolen Speed
    (172, 2.41),  // Stone Daggers
    (171, 0.51),  // Stoning
    (455, 0.49),  // Storm Chaser
    (108, 0.09),  // Suffering
    (851, 3.95),  // Sun and Moon Slash
    (1191, 1.65), // Sundering Attack
    (341, 5.09),  // Swift Chop
    (113, 0.14),  // Tainted Flesh
    (1069, 0.2),  // Taste of Pain
    (1099, 18.7), // Teinai's Crystals
    (1097, 1.33), // Teinai's Prison
    (1081, 2.14), // Teinai's Wind
    (324, 1.15),  // Thrill of Victory
    (424, 12.5),  // Throw Dirt
    (913, 0.55),  // Tranquil Was Tanasen
    (1213, 0.45), // Tranquility
    (946, 0.35),  // Trapper's Focus
    (992, 1.59),  // Triple Chop
    (446, 2.33),  // Troll Unguent
    (776, 12.5),  // Twisting Fangs
    (110, 1.08),  // Unholy Feast
    (911, 0.55),  // Union
    (934, 1.4),   // Unnatural Signet
    (783, 2.31),  // Unsuspecting Strike
    (1077, 1.14), // Vampiric Bite
    (153, 0.56),  // Vampiric Gaze
    (819, 0.07),  // Vampiric Spirit
    (1075, 0.26), // Vampiric Swarm
    (866, 0.58),  // Vapor Blade
    (790, 10.7),  // Vengeful Was Khanhei
    (964, 0.55),  // Vengeful Weapon
    (828, 0.3),   // Vile Miasma
    (155, 0.1),   // Vile Touch
    (1211, 0.73), // Viper's Nest
    (764, 0.55),  // Wail of Doom
    (794, 10.2),  // Wailing Weapon
    (1255, 0.31), // Wanderlust
    (177, 8.0),   // Ward Against Foes
    (938, 0.21),  // Ward of Stability
    (348, 7.3),   // "Watch Yourself!"
    (208, 0.91),  // Water Attunement
    (237, 0.63),  // Water Trident
    (987, 0.31),  // Way of the Empty Palm
    (159, 1.97),  // Weaken Armor
    (822, 0.22),  // Weaken Knees
    (1268, 0.56), // Weapon of Quickening
    (793, 0.87),  // Weapon of Warding
    (92, 0.03),   // Well of Blood
    (818, 3.49),  // Well of Weariness. 28 of 37 with nothing in its way
    (94, 0.39),   // Well of the Profane
    (1265, 0.27), // Wielder's Boon
    (321, 1.77),  // Wild Blow
    (1022, 1.23), // Wild Strike
    (1129, 1.49), // Word of Censure
    (282, 0.37),  // Word of Healing
    (1536, 0.28), // Wounding Strike
    (1137, 4.5),  // Yeti Smash
];

/// How much more often than an attack each skill is the first thing that a foe does in a fight. Foes choose that differently from what they
/// do later: 70 of 74 recorded ones began with Signet of Strength, and later it was one of a hundred of their skills. Of the wiki only
/// https://wiki.guildwars.com/wiki/Terrorweb_Dryder says how foes begin. Fitted to recorded fights on 27 maps. With 20 maps it came
/// out on one half of them like on the other, with a correlation of 0.81 over 191 skills.
const FIRST: [(u32, f32); 268] = [
    (1052, 0.22), // Accumulated Pain
    (257, 1.64),  // Aegis
    (174, 0.2),   // Aftershock
    (225, 0.57),  // Air Attunement
    (1246, 1.22), // Ancestors' Rage
    (85, 0.37),   // Animate Bone Minions
    (805, 0.09),  // Animate Vampiric Horror
    (435, 0.26),  // Apply Poison
    (842, 0.24),  // Arc Lightning
    (804, 0.93),  // Arcane Languor
    (1200, 3.9),  // Archer's Signet
    (1085, 5.96), // Ash Blast
    (771, 4.47),  // Aura of Displacement
    (180, 0.06),  // Aura of Restoration
    (905, 0.11),  // Auspicious Blow
    (334, 0.04),  // Axe Rake
    (272, 0.36),  // Balthazar's Aura
    (131, 1.07),  // Barbed Signet
    (458, 0.49),  // Barbed Trap
    (101, 9.6),   // Barbs
    (825, 1.21),  // Bed of Coals
    (1236, 0.8),  // Binding Chains
    (1068, 1.81), // Bitter Chill
    (1153, 0.24), // Blessing of the Kirin
    (973, 0.16),  // Blinding Powder
    (1076, 1.45), // Blood Drinker
    (947, 0.1),   // Brambles
    (1094, 1.3),  // Breath of Fire
    (1198, 6.15), // Broad Head Arrow
    (1258, 0.47), // Brutal Weapon
    (332, 1.0),   // Bull's Strike
    (823, 2.81),  // Burning Speed
    (403, 9.7),   // Called Shot
    (1225, 2.63), // Channeled Strike
    (144, 1.08),  // Chilblains
    (844, 1.05),  // Churning Earth
    (43, 1.21),   // Clumsiness
    (408, 10.0),  // Concussion Shot
    (182, 0.99),  // Conjure Flame
    (207, 0.84),  // Conjure Frost
    (859, 1.73),  // Conjure Nightmare
    (914, 0.68),  // Consume Soul
    (54, 0.79),   // Crippling Anguish
    (1038, 15.2), // Crippling Dagger
    (1018, 27.0), // Critical Eye
    (57, 3.26),   // Cry of Frustration
    (806, 1.53),  // Cultist's Fervor
    (330, 3.43),  // Cyclone Axe
    (1029, 0.49), // Dark Apostasy
    (1043, 19.9), // Dash
    (775, 0.04),  // Death Blossom
    (104, 3.29),  // Death Nova
    (952, 14.9),  // Death's Charge
    (105, 5.4),   // Deathly Swarm
    (406, 0.67),  // Debilitating Shot
    (234, 1.31),  // Deep Freeze
    (812, 0.1),   // Defiant Was Xinrae
    (129, 0.49),  // Defile Flesh
    (1152, 3.5),  // Demonic Agility
    (948, 9.74),  // Desperate Strike
    (920, 7.61),  // Destruction
    (402, 1.02),  // Determined Shot
    (355, 0.03),  // Devastating Hammer
    (923, 0.58),  // Disenchantment
    (337, 0.04),  // Dismember
    (1249, 11.9), // Displacement
    (340, 0.04),  // Disrupting Chop
    (1025, 0.89), // Disrupting Stab
    (325, 0.87),  // Distracting Blow
    (30, 1.02),   // Diversion
    (246, 0.14),  // Divine Intervention
    (1091, 0.24), // Double Dragon
    (907, 0.78),  // Dragon Slash
    (1086, 0.45), // Dragon's Stomp
    (68, 0.3),    // Drain Enchantment
    (311, 0.21),  // Draw Conditions
    (1224, 3.12), // Draw Spirit
    (1133, 12.1), // Drunken Blow
    (838, 0.57),  // Dwayna's Sorrow
    (1126, 1.35), // Empathic Removal
    (347, 2.24),  // Endure Pain
    (39, 1.16),   // Energy Surge
    (1079, 1.5),  // Enfeebling Touch
    (993, 10.8),  // Enraged Smash
    (784, 0.39),  // Entangling Asp
    (448, 0.08),  // Escape
    (40, 3.47),   // Ether Feast
    (959, 1.28),  // Ethereal Light
    (336, 0.04),  // Executioner's Strike
    (954, 1.03),  // Expel Hexes
    (990, 2.92),  // Expunge Enchantments
    (135, 2.59),  // Faintheartedness
    (997, 1.47),  // Famine
    (841, 5.7),   // Fetid Ground
    (850, 0.17),  // Fierce Blow
    (194, 1.45),  // Flare
    (1042, 19.6), // Flashing Blades
    (791, 0.27),  // Flesh of My Flesh
    (909, 2.35),  // Focused Shot
    (780, 0.01),  // Fox Fangs
    (19, 1.8),    // Fragility
    (904, 2.05),  // Furious Axe
    (162, 3.7),   // Gale
    (766, 8.43),  // Gaze of Contempt
    (200, 3.23),  // Glyph of Lesser Energy
    (789, 0.37),  // Grasping Was Kuurong
    (288, 0.13),  // Healing Breeze
    (1118, 0.9),  // Healing Burst
    (867, 0.13),  // Healing Light
    (274, 0.22),  // Healing Seed
    (1, 4.3),     // Healing Signet
    (313, 0.04),  // Healing Touch
    (958, 5.75),  // Healing Whisper
    (1032, 0.32), // Heart of Shadow
    (1117, 1.61), // Heaven's Delight
    (10, 0.27),   // Hex Breaker
    (391, 6.41),  // Hunter's Shot
    (214, 0.56),  // Ice Spear
    (211, 1.68),  // Ice Spikes
    (903, 0.78),  // Icy Prism
    (899, 0.99),  // Images of Remorse
    (76, 1.58),   // Imagined Burden
    (183, 0.72),  // Inferno
    (292, 4.8),   // Infuse Health
    (786, 1.19),  // Iron Palm
    (356, 2.86),  // Irresistible Blow
    (782, 0.74),  // Jagged Strike
    (1135, 9.71), // Jaizhenju Strike
    (763, 1.15),  // Jaundiced Gaze
    (1021, 0.01), // Jungle Strike
    (433, 0.59),  // Kindle Arrows
    (1056, 1.03), // Kitah's Burden
    (961, 0.27),  // Lacerate
    (849, 0.17),  // Lacerating Chop
    (824, 0.48),  // Lava Arrows
    (1023, 1.34), // Leaping Mantis Sting
    (1134, 1.88), // Leviathan's Sweep
    (1251, 0.47), // Life
    (241, 200.0), // Life Bond
    (229, 0.16),  // Lightning Orb
    (232, 0.5),   // Lightning Touch
    (1030, 11.7), // Locust's Fury
    (215, 3.4),   // Maelstrom
    (2083, 1.36), // Mandragor's Charge
    (908, 0.73),  // Marauder's Shot
    (853, 3.3),   // Melandru's Shot
    (290, 0.25),  // Mending
    (185, 2.04),  // Mind Burn
    (209, 0.77),  // Mind Freeze
    (795, 42.1),  // Nightmare Weapon
    (891, 0.5),   // "None Shall Pass!"
    (219, 0.68),  // Obsidian Flame
    (863, 2.31),  // Order of Apostasy
    (281, 7.0),   // Orison of Healing
    (898, 0.42),  // Overload
    (1247, 6.06), // Pain
    (99, 5.69),   // Parasitic Bond
    (392, 1.2),   // Pin Down
    (154, 0.72),  // Plague Touch
    (322, 0.98),  // Power Attack
    (803, 0.78),  // Power Leech
    (931, 0.17),  // Power Return
    (394, 0.38),  // Power Shot
    (400, 4.5),   // Precision Shot
    (831, 0.06),  // Primal Rage
    (397, 2.82),  // Quick Shot
    (892, 0.31),  // Quivering Blade
    (830, 3.43),  // Ray of Judgment
    (981, 3.71),  // Recuperation
    (873, 0.34),  // Resurrect (monster skill)
    (248, 1.28),  // Retribution
    (307, 0.18),  // Reversal of Fortune
    (848, 1.28),  // Reverse Hex
    (836, 0.23),  // Ride the Lightning
    (137, 6.52),  // Rigor Mortis
    (935, 0.57),  // Rising Bile
    (1217, 84.0), // Ritual Lord
    (106, 1.61),  // Rotting Flesh
    (1201, 0.58), // Savage Pounce
    (426, 6.15),  // Savage Shot
    (815, 172.5), // Scorpion Wire
    (1088, 0.14), // Second Wind
    (893, 0.9),   // Seeking Arrows
    (386, 2.84),  // Seeking Blade
    (826, 0.19),  // Shadow Form
    (814, 10.4),  // Shadow Refuge
    (928, 6.6),   // Shadow Shroud
    (871, 0.8),   // Shadowsong
    (69, 0.19),   // Shatter Enchantment
    (67, 0.02),   // Shatter Hex
    (809, 0.83),  // Shatterstone
    (885, 0.7),   // Shield Guardian
    (261, 0.23),  // Shield of Regeneration
    (299, 4.25),  // Shielding Hands
    (1146, 7.59), // Shove
    (293, 0.07),  // Signet of Devotion
    (860, 0.17),  // Signet of Disruption
    (294, 7.58),  // Signet of Judgment
    (1269, 5.6),  // Signet of Rage
    (887, 1.43),  // Signet of Rejuvenation
    (944, 188.0), // Signet of Strength
    (951, 105.7), // Siphon Speed
    (827, 118.3), // Siphon Strength
    (1084, 1.8),  // Sliver Armor
    (1090, 1.08), // Smoldering Embers
    (854, 1.05),  // Snare
    (1151, 16.4), // Song of the Mists
    (1266, 9.23), // Soothing
    (1233, 2.06), // Soothing Memories
    (96, 0.39),   // Soul Feast
    (1130, 1.17), // Spear of Light
    (957, 1.61),  // Spell Shield
    (461, 0.67),  // Spike Trap
    (919, 2.11),  // Spirit Burn
    (915, 0.93),  // Spirit Light
    (910, 1.38),  // Spirit Rift
    (962, 0.01),  // Spirit Transfer
    (852, 4.45),  // Splinter Shot
    (1066, 0.86), // Spoil Victor
    (360, 1.99),  // Staggering Blow
    (1095, 2.2),  // Star Burst
    (880, 0.25),  // Stolen Speed
    (171, 0.34),  // Stoning
    (455, 0.18),  // Storm Chaser
    (108, 6.34),  // Suffering
    (1191, 2.65), // Sundering Attack
    (341, 3.27),  // Swift Chop
    (1099, 0.44), // Teinai's Crystals
    (1097, 0.35), // Teinai's Prison
    (1081, 11.3), // Teinai's Wind
    (324, 9.6),   // Thrill of Victory
    (424, 10.3),  // Throw Dirt
    (913, 2.94),  // Tranquil Was Tanasen
    (946, 0.34),  // Trapper's Focus
    (992, 7.09),  // Triple Chop
    (446, 1.6),   // Troll Unguent
    (776, 0.04),  // Twisting Fangs
    (110, 0.4),   // Unholy Feast
    (934, 1.75),  // Unnatural Signet
    (783, 1.5),   // Unsuspecting Strike
    (1077, 1.64), // Vampiric Bite
    (153, 0.58),  // Vampiric Gaze
    (819, 0.45),  // Vampiric Spirit
    (1075, 1.34), // Vampiric Swarm
    (866, 0.53),  // Vapor Blade
    (790, 0.32),  // Vengeful Was Khanhei
    (964, 0.48),  // Vengeful Weapon
    (828, 1.76),  // Vile Miasma
    (155, 0.15),  // Vile Touch
    (1211, 0.85), // Viper's Nest
    (764, 5.3),   // Wail of Doom
    (794, 8.41),  // Wailing Weapon
    (1255, 3.9),  // Wanderlust
    (177, 0.23),  // Ward Against Foes
    (348, 4.6),   // "Watch Yourself!"
    (208, 0.53),  // Water Attunement
    (237, 1.13),  // Water Trident
    (987, 2.89),  // Way of the Empty Palm
    (159, 2.23),  // Weaken Armor
    (822, 10.7),  // Weaken Knees
    (1268, 76.3), // Weapon of Quickening
    (793, 9.38),  // Weapon of Warding
    (92, 0.04),   // Well of Blood
    (818, 3.2),   // Well of Weariness, see above
    (1265, 2.67), // Wielder's Boon
    (321, 2.37),  // Wild Blow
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
