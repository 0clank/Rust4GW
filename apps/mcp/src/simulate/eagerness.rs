//! How eager foes are to use each skill.
//!
//! The wiki says for only a few skills when foes use them, and never how often. In recordings they did not take each one as soon as it was
//! ready: warriors used Endure Pain at a quarter of their chances, and rangers Escape at one of twelve.

/// By skill, how eager foes are to use it: below 1 the part of the times that they think of it when it is ready, and above how much more
/// often than another one they take it. Fitted to 18,000 recorded skills of foes on 20 maps until simulated ones began them as often. On
/// one half of the maps it came out like on the other.
const EAGERNESS: [(u32, f32); 230] = [
    (348, 3.7),   // "Watch Yourself!"
    (1052, 1.68), // Accumulated Pain
    (257, 2.89),  // Aegis
    (174, 0.51),  // Aftershock
    (225, 0.23),  // Air Attunement
    (1246, 1.14), // Ancestors' Rage
    (85, 2.52),   // Animate Bone Minions
    (435, 1.2),   // Apply Poison
    (804, 0.2),   // Arcane Languor
    (1085, 0.8),  // Ash Blast
    (180, 0.03),  // Aura of Restoration
    (334, 0.38),  // Axe Rake
    (28, 4.9),    // Backfire
    (131, 0.31),  // Barbed Signet
    (458, 0.59),  // Barbed Trap
    (101, 1.85),  // Barbs
    (1236, 0.63), // Binding Chains
    (1068, 1.68), // Bitter Chill
    (941, 0.68),  // Blessed Light
    (1153, 0.1),  // Blessing of the Kirin
    (973, 4.4),   // Blinding Powder
    (1076, 1.25), // Blood Drinker
    (235, 0.32),  // Blurred Vision
    (947, 0.04),  // Brambles
    (1198, 0.62), // Broad Head Arrow
    (1258, 0.14), // Brutal Weapon
    (403, 2.82),  // Called Shot
    (1225, 0.74), // Channeled Strike
    (144, 0.5),   // Chilblains
    (844, 1.37),  // Churning Earth
    (1215, 1.61), // Clamor of Souls
    (43, 4.1),    // Clumsiness
    (408, 0.8),   // Concussion Shot
    (182, 0.57),  // Conjure Flame
    (207, 0.53),  // Conjure Frost
    (859, 0.35),  // Conjure Nightmare
    (31, 1.83),   // Conjure Phantasm
    (914, 0.36),  // Consume Soul
    (54, 0.31),   // Crippling Anguish
    (1038, 4.2),  // Crippling Dagger
    (1018, 0.64), // Critical Eye
    (57, 1.57),   // Cry of Frustration
    (806, 3.8),   // Cultist's Fervor
    (1029, 0.11), // Dark Apostasy
    (1043, 0.44), // Dash
    (775, 0.51),  // Death Blossom
    (104, 1.17),  // Death Nova
    (105, 1.33),  // Deathly Swarm
    (812, 0.3),   // Defiant Was Xinrae
    (129, 0.28),  // Defile Flesh
    (1152, 1.24), // Demonic Agility
    (948, 0.86),  // Desperate Strike
    (920, 1.93),  // Destruction
    (355, 0.61),  // Devastating Hammer
    (923, 0.49),  // Disenchantment
    (337, 0.46),  // Dismember
    (1249, 1.84), // Displacement
    (340, 0.81),  // Disrupting Chop
    (325, 1.34),  // Distracting Blow
    (30, 0.52),   // Diversion
    (246, 0.37),  // Divine Intervention
    (1091, 0.82), // Double Dragon
    (907, 0.41),  // Dragon Slash
    (1086, 0.66), // Dragon's Stomp
    (311, 0.52),  // Draw Conditions
    (1224, 0.5),  // Draw Spirit
    (1133, 3.2),  // Drunken Blow
    (838, 0.65),  // Dwayna's Sorrow
    (74, 0.2),    // Echo
    (1126, 0.75), // Empathic Removal
    (347, 1.14),  // Endure Pain
    (118, 0.41),  // Enfeebling Blood
    (1079, 1.13), // Enfeebling Touch
    (993, 3.6),   // Enraged Smash
    (784, 1.16),  // Entangling Asp
    (448, 0.6),   // Escape
    (40, 0.8),    // Ether Feast
    (959, 0.52),  // Ethereal Light
    (990, 8.0),   // Expunge Enchantments
    (135, 0.75),  // Faintheartedness
    (841, 2.31),  // Fetid Ground
    (194, 1.36),  // Flare
    (1042, 1.27), // Flashing Blades
    (909, 1.41),  // Focused Shot
    (780, 0.55),  // Fox Fangs
    (19, 0.29),   // Fragility
    (904, 0.7),   // Furious Axe
    (162, 1.16),  // Gale
    (766, 7.6),   // Gaze of Contempt
    (200, 1.48),  // Glyph of Lesser Energy
    (789, 3.3),   // Grasping Was Kuurong
    (288, 0.59),  // Healing Breeze
    (867, 0.81),  // Healing Light
    (274, 0.67),  // Healing Seed
    (1, 6.8),     // Healing Signet
    (313, 0.79),  // Healing Touch
    (1117, 0.69), // Heaven's Delight
    (10, 2.61),   // Hex Breaker
    (214, 0.83),  // Ice Spear
    (211, 0.38),  // Ice Spikes
    (903, 2.19),  // Icy Prism
    (899, 0.64),  // Images of Remorse
    (76, 1.14),   // Imagined Burden
    (191, 8.0),   // Immolate
    (183, 0.5),   // Inferno
    (292, 8.0),   // Infuse Health
    (786, 0.36),  // Iron Palm
    (1135, 2.17), // Jaizhenju Strike
    (763, 0.19),  // Jaundiced Gaze
    (1021, 1.6),  // Jungle Strike
    (1119, 1.91), // Karei's Healing Circle
    (1056, 0.36), // Kitah's Burden
    (961, 0.05),  // Lacerate
    (824, 1.15),  // Lava Arrows
    (1251, 0.86), // Life
    (562, 0.64),  // Lightning Orb
    (232, 0.83),  // Lightning Touch
    (142, 0.31),  // Lingering Curse
    (215, 1.73),  // Maelstrom
    (908, 1.36),  // Marauder's Shot
    (853, 1.64),  // Melandru's Shot
    (290, 0.35),  // Mending
    (185, 2.35),  // Mind Burn
    (209, 0.79),  // Mind Freeze
    (49, 0.36),   // Mind Wrack
    (795, 2.82),  // Nightmare Weapon
    (219, 3.3),   // Obsidian Flame
    (864, 0.57),  // Oppressive Gaze
    (863, 0.71),  // Order of Apostasy
    (281, 1.86),  // Orison of Healing
    (898, 0.69),  // Overload
    (1247, 0.29), // Pain
    (1237, 8.0),  // Painful Bond
    (99, 0.74),   // Parasitic Bond
    (154, 0.86),  // Plague Touch
    (25, 0.25),   // Power Drain
    (394, 0.61),  // Power Shot
    (400, 0.87),  // Precision Shot
    (831, 0.32),  // Primal Rage
    (397, 0.8),   // Quick Shot
    (892, 0.83),  // Quivering Blade
    (830, 6.1),   // Ray of Judgment
    (981, 8.0),   // Recuperation
    (873, 0.37),  // Resurrect (monster skill)
    (248, 0.13),  // Retribution
    (848, 1.66),  // Reverse Hex
    (836, 0.37),  // Ride the Lightning
    (137, 6.9),   // Rigor Mortis
    (935, 1.39),  // Rising Bile
    (1217, 8.0),  // Ritual Lord
    (106, 0.31),  // Rotting Flesh
    (204, 0.51),  // Rust
    (815, 5.0),   // Scorpion Wire
    (1088, 0.26), // Second Wind
    (386, 0.7),   // Seeking Blade
    (826, 0.2),   // Shadow Form
    (814, 2.23),  // Shadow Refuge
    (928, 0.61),  // Shadow Shroud
    (871, 0.65),  // Shadowsong
    (900, 0.16),  // Shared Burden
    (69, 1.93),   // Shatter Enchantment
    (67, 0.38),   // Shatter Hex
    (885, 0.88),  // Shield Guardian
    (261, 0.32),  // Shield of Regeneration
    (1031, 0.5),  // Shroud of Distress
    (293, 0.28),  // Signet of Devotion
    (860, 0.35),  // Signet of Disruption
    (294, 1.69),  // Signet of Judgment
    (1269, 0.54), // Signet of Rage
    (887, 2.21),  // Signet of Rejuvenation
    (944, 0.31),  // Signet of Strength
    (951, 0.35),  // Siphon Speed
    (827, 1.16),  // Siphon Strength
    (1084, 1.5),  // Sliver Armor
    (854, 1.14),  // Snare
    (1151, 6.3),  // Song of the Mists
    (1266, 0.81), // Soothing
    (96, 1.26),   // Soul Feast
    (1130, 1.25), // Spear of Light
    (273, 0.16),  // Spell Breaker
    (957, 0.76),  // Spell Shield
    (461, 0.54),  // Spike Trap
    (1114, 0.8),  // Spirit Bond
    (919, 0.53),  // Spirit Burn
    (915, 0.3),   // Spirit Light
    (910, 0.81),  // Spirit Rift
    (66, 0.28),   // Spirit Shackles
    (962, 5.6),   // Spirit Transfer
    (792, 0.63),  // Splinter Weapon
    (1066, 0.87), // Spoil Victor
    (360, 0.71),  // Staggering Blow
    (1095, 1.52), // Star Burst
    (880, 0.34),  // Stolen Speed
    (455, 0.49),  // Storm Chaser
    (108, 0.38),  // Suffering
    (341, 1.38),  // Swift Chop
    (1099, 2.4),  // Teinai's Crystals
    (1097, 1.26), // Teinai's Prison
    (1081, 5.4),  // Teinai's Wind
    (324, 1.24),  // Thrill of Victory
    (424, 8.0),   // Throw Dirt
    (913, 0.77),  // Tranquil Was Tanasen
    (1213, 0.45), // Tranquility
    (946, 0.14),  // Trapper's Focus
    (446, 2.73),  // Troll Unguent
    (911, 0.45),  // Union
    (1077, 1.51), // Vampiric Bite
    (153, 2.64),  // Vampiric Gaze
    (1075, 1.43), // Vampiric Swarm
    (866, 0.55),  // Vapor Blade
    (790, 3.7),   // Vengeful Was Khanhei
    (964, 2.31),  // Vengeful Weapon
    (828, 0.76),  // Vile Miasma
    (155, 0.12),  // Vile Touch
    (1211, 0.61), // Viper's Nest
    (764, 8.0),   // Wail of Doom
    (794, 8.0),   // Wailing Weapon
    (1255, 0.25), // Wanderlust
    (177, 4.2),   // Ward Against Foes
    (938, 0.21),  // Ward of Stability
    (208, 0.27),  // Water Attunement
    (159, 1.33),  // Weaken Armor
    (1268, 1.38), // Weapon of Quickening
    (92, 0.28),   // Well of Blood
    (818, 1.2),   // Well of Weariness
    (94, 0.39),   // Well of the Profane
    (1265, 0.29), // Wielder's Boon
    (321, 1.26),  // Wild Blow
    (1022, 0.4),  // Wild Strike
    (282, 0.37),  // Word of Healing
];

/// 1 for a skill that nobody has recorded often enough.
pub fn of(skill: u32) -> f32 {
    let its = EAGERNESS.iter().find(|(id, _)| *id == skill);
    its.map_or(1.0, |(_, often)| *often)
}
