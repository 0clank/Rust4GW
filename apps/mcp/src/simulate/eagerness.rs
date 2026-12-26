//! How eager foes are to use each skill.
//!
//! The wiki says for only a few skills when foes use them, and never how often. In recordings they did not take each one as soon as it was
//! ready: warriors used Endure Pain at a quarter of their chances, and rangers Escape at one of twelve.

/// By skill, how eager foes are to use it: below 1 the part of the times that they think of it when it is ready, and above how much more
/// often than another one they take it. Fitted to 18,000 recorded skills of foes on 20 maps until simulated ones began them as often. On
/// one half of the maps it came out like on the other.
const EAGERNESS: [(u32, f32); 227] = [
    (348, 4.1),   // "Watch Yourself!"
    (257, 3.6),   // Aegis
    (174, 0.44),  // Aftershock
    (225, 0.29),  // Air Attunement
    (1246, 1.14), // Ancestors' Rage
    (85, 2.5),    // Animate Bone Minions
    (435, 1.16),  // Apply Poison
    (804, 0.2),   // Arcane Languor
    (1085, 0.69), // Ash Blast
    (180, 0.02),  // Aura of Restoration
    (334, 0.48),  // Axe Rake
    (28, 3.1),    // Backfire
    (272, 0.86),  // Balthazar's Aura
    (131, 0.31),  // Barbed Signet
    (458, 0.59),  // Barbed Trap
    (101, 2.0),   // Barbs
    (1236, 0.54), // Binding Chains
    (1068, 1.71), // Bitter Chill
    (941, 0.68),  // Blessed Light
    (1153, 0.1),  // Blessing of the Kirin
    (973, 5.2),   // Blinding Powder
    (235, 0.32),  // Blurred Vision
    (947, 0.04),  // Brambles
    (1198, 0.61), // Broad Head Arrow
    (1258, 0.14), // Brutal Weapon
    (403, 2.79),  // Called Shot
    (1225, 0.63), // Channeled Strike
    (144, 0.43),  // Chilblains
    (844, 1.5),   // Churning Earth
    (1215, 1.49), // Clamor of Souls
    (43, 3.2),    // Clumsiness
    (408, 0.64),  // Concussion Shot
    (182, 0.67),  // Conjure Flame
    (207, 0.53),  // Conjure Frost
    (859, 0.31),  // Conjure Nightmare
    (31, 1.24),   // Conjure Phantasm
    (914, 0.35),  // Consume Soul
    (54, 0.32),   // Crippling Anguish
    (1038, 4.4),  // Crippling Dagger
    (1018, 0.84), // Critical Eye
    (806, 4.2),   // Cultist's Fervor
    (1029, 0.12), // Dark Apostasy
    (1043, 0.43), // Dash
    (775, 0.51),  // Death Blossom
    (952, 1.26),  // Death's Charge
    (105, 1.36),  // Deathly Swarm
    (812, 0.34),  // Defiant Was Xinrae
    (129, 0.23),  // Defile Flesh
    (1152, 1.16), // Demonic Agility
    (948, 0.8),   // Desperate Strike
    (920, 1.69),  // Destruction
    (355, 0.54),  // Devastating Hammer
    (923, 0.41),  // Disenchantment
    (337, 0.53),  // Dismember
    (1249, 1.35), // Displacement
    (340, 0.77),  // Disrupting Chop
    (325, 1.81),  // Distracting Blow
    (30, 0.52),   // Diversion
    (246, 0.38),  // Divine Intervention
    (1091, 0.73), // Double Dragon
    (907, 0.31),  // Dragon Slash
    (1086, 0.59), // Dragon's Stomp
    (311, 0.52),  // Draw Conditions
    (1224, 0.47), // Draw Spirit
    (1133, 2.87), // Drunken Blow
    (838, 0.6),   // Dwayna's Sorrow
    (74, 0.19),   // Echo
    (1126, 0.78), // Empathic Removal
    (347, 1.23),  // Endure Pain
    (118, 0.33),  // Enfeebling Blood
    (1079, 1.19), // Enfeebling Touch
    (993, 3.2),   // Enraged Smash
    (448, 0.57),  // Escape
    (40, 0.75),   // Ether Feast
    (959, 0.54),  // Ethereal Light
    (990, 8.0),   // Expunge Enchantments
    (135, 0.68),  // Faintheartedness
    (841, 2.1),   // Fetid Ground
    (194, 1.37),  // Flare
    (1042, 1.31), // Flashing Blades
    (909, 1.51),  // Focused Shot
    (780, 0.51),  // Fox Fangs
    (19, 0.31),   // Fragility
    (904, 0.77),  // Furious Axe
    (162, 0.87),  // Gale
    (766, 8.0),   // Gaze of Contempt
    (200, 1.69),  // Glyph of Lesser Energy
    (789, 1.47),  // Grasping Was Kuurong
    (288, 0.55),  // Healing Breeze
    (867, 0.71),  // Healing Light
    (274, 0.43),  // Healing Seed
    (1, 7.6),     // Healing Signet
    (313, 0.8),   // Healing Touch
    (1117, 0.6),  // Heaven's Delight
    (10, 3.7),    // Hex Breaker
    (214, 0.84),  // Ice Spear
    (211, 0.42),  // Ice Spikes
    (903, 2.11),  // Icy Prism
    (899, 0.58),  // Images of Remorse
    (191, 8.0),   // Immolate
    (183, 0.5),   // Inferno
    (292, 8.0),   // Infuse Health
    (786, 0.27),  // Iron Palm
    (782, 0.83),  // Jagged Strike
    (1135, 1.9),  // Jaizhenju Strike
    (763, 0.22),  // Jaundiced Gaze
    (1021, 1.65), // Jungle Strike
    (1119, 1.48), // Karei's Healing Circle
    (433, 1.37),  // Kindle Arrows
    (1056, 0.35), // Kitah's Burden
    (961, 0.04),  // Lacerate
    (824, 1.15),  // Lava Arrows
    (1251, 0.71), // Life
    (562, 0.56),  // Lightning Orb
    (232, 0.75),  // Lightning Touch
    (142, 0.27),  // Lingering Curse
    (215, 1.59),  // Maelstrom
    (908, 1.27),  // Marauder's Shot
    (853, 1.59),  // Melandru's Shot
    (290, 0.3),   // Mending
    (185, 2.4),   // Mind Burn
    (49, 0.36),   // Mind Wrack
    (795, 2.54),  // Nightmare Weapon
    (219, 4.4),   // Obsidian Flame
    (864, 0.47),  // Oppressive Gaze
    (863, 0.68),  // Order of Apostasy
    (281, 1.65),  // Orison of Healing
    (898, 0.61),  // Overload
    (1247, 0.27), // Pain
    (1237, 8.0),  // Painful Bond
    (99, 0.75),   // Parasitic Bond
    (154, 0.75),  // Plague Touch
    (25, 0.2),    // Power Drain
    (394, 0.59),  // Power Shot
    (400, 0.67),  // Precision Shot
    (831, 0.31),  // Primal Rage
    (397, 0.8),   // Quick Shot
    (892, 0.79),  // Quivering Blade
    (830, 4.3),   // Ray of Judgment
    (981, 8.0),   // Recuperation
    (873, 0.33),  // Resurrect (monster skill)
    (248, 0.13),  // Retribution
    (848, 0.86),  // Reverse Hex
    (836, 0.32),  // Ride the Lightning
    (137, 6.7),   // Rigor Mortis
    (935, 1.31),  // Rising Bile
    (1217, 8.0),  // Ritual Lord
    (106, 0.31),  // Rotting Flesh
    (204, 0.75),  // Rust
    (815, 4.6),   // Scorpion Wire
    (1088, 0.41), // Second Wind
    (386, 0.69),  // Seeking Blade
    (826, 0.2),   // Shadow Form
    (814, 2.07),  // Shadow Refuge
    (928, 0.51),  // Shadow Shroud
    (871, 0.46),  // Shadowsong
    (900, 0.13),  // Shared Burden
    (69, 2.04),   // Shatter Enchantment
    (67, 0.32),   // Shatter Hex
    (809, 0.87),  // Shatterstone
    (885, 1.54),  // Shield Guardian
    (261, 0.36),  // Shield of Regeneration
    (1146, 0.82), // Shove
    (1031, 0.5),  // Shroud of Distress
    (293, 0.45),  // Signet of Devotion
    (860, 0.41),  // Signet of Disruption
    (294, 1.45),  // Signet of Judgment
    (1269, 0.74), // Signet of Rage
    (887, 2.17),  // Signet of Rejuvenation
    (944, 0.35),  // Signet of Strength
    (951, 0.32),  // Siphon Speed
    (1084, 1.5),  // Sliver Armor
    (1151, 6.1),  // Song of the Mists
    (1266, 0.61), // Soothing
    (96, 1.26),   // Soul Feast
    (273, 0.16),  // Spell Breaker
    (957, 0.86),  // Spell Shield
    (461, 0.52),  // Spike Trap
    (1114, 0.72), // Spirit Bond
    (919, 0.53),  // Spirit Burn
    (915, 0.2),   // Spirit Light
    (910, 0.79),  // Spirit Rift
    (66, 0.28),   // Spirit Shackles
    (962, 3.5),   // Spirit Transfer
    (792, 0.74),  // Splinter Weapon
    (1066, 0.73), // Spoil Victor
    (360, 0.71),  // Staggering Blow
    (1095, 1.81), // Star Burst
    (880, 0.31),  // Stolen Speed
    (455, 0.49),  // Storm Chaser
    (108, 0.33),  // Suffering
    (341, 1.21),  // Swift Chop
    (1069, 0.2),  // Taste of Pain
    (1099, 2.11), // Teinai's Crystals
    (1097, 1.33), // Teinai's Prison
    (1081, 4.8),  // Teinai's Wind
    (324, 1.15),  // Thrill of Victory
    (424, 8.0),   // Throw Dirt
    (913, 0.72),  // Tranquil Was Tanasen
    (1213, 0.45), // Tranquility
    (946, 0.14),  // Trapper's Focus
    (446, 2.61),  // Troll Unguent
    (911, 0.37),  // Union
    (1077, 1.3),  // Vampiric Bite
    (153, 2.13),  // Vampiric Gaze
    (1075, 1.34), // Vampiric Swarm
    (866, 0.59),  // Vapor Blade
    (790, 5.2),   // Vengeful Was Khanhei
    (964, 2.48),  // Vengeful Weapon
    (828, 0.68),  // Vile Miasma
    (155, 0.1),   // Vile Touch
    (1211, 0.58), // Viper's Nest
    (764, 8.0),   // Wail of Doom
    (794, 8.0),   // Wailing Weapon
    (1255, 0.3),  // Wanderlust
    (177, 8.0),   // Ward Against Foes
    (938, 0.21),  // Ward of Stability
    (208, 0.23),  // Water Attunement
    (987, 1.62),  // Way of the Empty Palm
    (159, 1.51),  // Weaken Armor
    (1268, 1.29), // Weapon of Quickening
    (92, 0.24),   // Well of Blood
    (94, 0.39),   // Well of the Profane
    (1265, 0.14), // Wielder's Boon
    (321, 1.19),  // Wild Blow
    (1022, 0.41), // Wild Strike
    (282, 0.42),  // Word of Healing
];

/// 1 for a skill that nobody has recorded often enough.
pub fn of(skill: u32) -> f32 {
    let its = EAGERNESS.iter().find(|(id, _)| *id == skill);
    its.map_or(1.0, |(_, often)| *often)
}
