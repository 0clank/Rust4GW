//! How eager foes are to use each skill.
//!
//! The wiki says for only a few skills when foes use them, and never how often. In recordings they did not take each one as soon as it was
//! ready: warriors used Endure Pain at a quarter of their chances, and rangers Escape at one of twelve.

/// By skill, how eager foes are to use it: below 1 the part of the times that they think of it when it is ready, and above how much more
/// often than another one they take it. Fitted to 18,000 recorded skills of foes on 20 maps until simulated ones began them as often. On
/// one half of the maps it came out like on the other.
const EAGERNESS: [(u32, f32); 212] = [
    (348, 2.49),  // "Watch Yourself!"
    (1052, 1.75), // Accumulated Pain
    (257, 1.5),   // Aegis
    (174, 0.4),   // Aftershock
    (225, 0.24),  // Air Attunement
    (1246, 1.28), // Ancestors' Rage
    (85, 3.31),   // Animate Bone Minions
    (435, 1.42),  // Apply Poison
    (804, 0.43),  // Arcane Languor
    (1085, 0.78), // Ash Blast
    (180, 0.07),  // Aura of Restoration
    (334, 0.4),   // Axe Rake
    (28, 8.0),    // Backfire
    (272, 0.47),  // Balthazar's Aura
    (131, 0.29),  // Barbed Signet
    (458, 0.76),  // Barbed Trap
    (101, 1.38),  // Barbs
    (1068, 1.79), // Bitter Chill
    (1153, 0.1),  // Blessing of the Kirin
    (973, 3.41),  // Blinding Powder
    (1076, 1.24), // Blood Drinker
    (235, 0.32),  // Blurred Vision
    (947, 0.05),  // Brambles
    (1198, 0.62), // Broad Head Arrow
    (1258, 0.13), // Brutal Weapon
    (403, 3.27),  // Called Shot
    (144, 0.82),  // Chilblains
    (43, 6.02),   // Clumsiness
    (408, 8.0),   // Concussion Shot
    (182, 0.52),  // Conjure Flame
    (207, 0.58),  // Conjure Frost
    (859, 0.67),  // Conjure Nightmare
    (31, 4.59),   // Conjure Phantasm
    (914, 0.4),   // Consume Soul
    (54, 0.35),   // Crippling Anguish
    (1038, 3.46), // Crippling Dagger
    (1018, 0.82), // Critical Eye
    (57, 2.11),   // Cry of Frustration
    (806, 5.97),  // Cultist's Fervor
    (1029, 0.14), // Dark Apostasy
    (1043, 0.47), // Dash
    (775, 0.51),  // Death Blossom
    (104, 0.79),  // Death Nova
    (105, 1.34),  // Deathly Swarm
    (812, 0.4),   // Defiant Was Xinrae
    (129, 0.27),  // Defile Flesh
    (1152, 1.59), // Demonic Agility
    (920, 2.07),  // Destruction
    (923, 1.18),  // Disenchantment
    (337, 0.59),  // Dismember
    (1249, 3.27), // Displacement
    (325, 8.0),   // Distracting Blow
    (30, 0.74),   // Diversion
    (246, 0.47),  // Divine Intervention
    (907, 0.32),  // Dragon Slash
    (1086, 0.72), // Dragon's Stomp
    (311, 0.52),  // Draw Conditions
    (1224, 0.64), // Draw Spirit
    (1133, 4.35), // Drunken Blow
    (838, 0.62),  // Dwayna's Sorrow
    (74, 0.2),    // Echo
    (118, 0.41),  // Enfeebling Blood
    (993, 3.83),  // Enraged Smash
    (784, 1.57),  // Entangling Asp
    (448, 0.5),   // Escape
    (40, 1.13),   // Ether Feast
    (959, 0.55),  // Ethereal Light
    (990, 8.0),   // Expunge Enchantments
    (135, 0.67),  // Faintheartedness
    (841, 2.05),  // Fetid Ground
    (194, 1.23),  // Flare
    (909, 1.59),  // Focused Shot
    (780, 0.54),  // Fox Fangs
    (19, 0.38),   // Fragility
    (904, 0.87),  // Furious Axe
    (162, 1.32),  // Gale
    (766, 4.7),   // Gaze of Contempt
    (789, 8.0),   // Grasping Was Kuurong
    (1118, 1.28), // Healing Burst
    (867, 0.83),  // Healing Light
    (1, 3.88),    // Healing Signet
    (958, 1.62),  // Healing Whisper
    (1117, 0.65), // Heaven's Delight
    (10, 0.57),   // Hex Breaker
    (391, 1.31),  // Hunter's Shot
    (214, 0.85),  // Ice Spear
    (211, 0.45),  // Ice Spikes
    (903, 2.53),  // Icy Prism
    (899, 0.7),   // Images of Remorse
    (76, 5.76),   // Imagined Burden
    (191, 8.0),   // Immolate
    (183, 0.36),  // Inferno
    (292, 8.0),   // Infuse Health
    (786, 0.45),  // Iron Palm
    (1135, 3.52), // Jaizhenju Strike
    (763, 0.24),  // Jaundiced Gaze
    (1021, 2.01), // Jungle Strike
    (1119, 2.53), // Karei's Healing Circle
    (433, 1.85),  // Kindle Arrows
    (1056, 0.43), // Kitah's Burden
    (961, 0.06),  // Lacerate
    (824, 1.22),  // Lava Arrows
    (1251, 4.59), // Life
    (562, 0.76),  // Lightning Orb
    (232, 0.8),   // Lightning Touch
    (142, 0.28),  // Lingering Curse
    (215, 1.46),  // Maelstrom
    (908, 1.3),   // Marauder's Shot
    (853, 1.87),  // Melandru's Shot
    (290, 0.24),  // Mending
    (185, 1.96),  // Mind Burn
    (209, 0.85),  // Mind Freeze
    (49, 0.61),   // Mind Wrack
    (795, 2.46),  // Nightmare Weapon
    (218, 1.2),   // Obsidian Flesh
    (864, 0.57),  // Oppressive Gaze
    (863, 1.4),   // Order of Apostasy
    (281, 2.37),  // Orison of Healing
    (898, 0.73),  // Overload
    (1247, 0.31), // Pain
    (1237, 8.0),  // Painful Bond
    (99, 0.78),   // Parasitic Bond
    (154, 0.74),  // Plague Touch
    (25, 0.25),   // Power Drain
    (394, 0.61),  // Power Shot
    (400, 0.72),  // Precision Shot
    (831, 0.24),  // Primal Rage
    (397, 0.82),  // Quick Shot
    (830, 7.94),  // Ray of Judgment
    (981, 6.09),  // Recuperation
    (873, 0.62),  // Resurrect (monster skill)
    (248, 0.18),  // Retribution
    (307, 1.24),  // Reversal of Fortune
    (848, 3.65),  // Reverse Hex
    (836, 0.37),  // Ride the Lightning
    (137, 5.84),  // Rigor Mortis
    (935, 1.5),   // Rising Bile
    (1217, 8.0),  // Ritual Lord
    (106, 0.31),  // Rotting Flesh
    (204, 0.54),  // Rust
    (815, 3.77),  // Scorpion Wire
    (893, 1.23),  // Seeking Arrows
    (826, 0.37),  // Shadow Form
    (814, 1.97),  // Shadow Refuge
    (928, 0.68),  // Shadow Shroud
    (900, 0.21),  // Shared Burden
    (69, 1.87),   // Shatter Enchantment
    (67, 0.5),    // Shatter Hex
    (885, 0.29),  // Shield Guardian
    (261, 0.46),  // Shield of Regeneration
    (1146, 1.82), // Shove
    (1031, 0.5),  // Shroud of Distress
    (293, 0.33),  // Signet of Devotion
    (860, 0.5),   // Signet of Disruption
    (294, 1.6),   // Signet of Judgment
    (1269, 0.73), // Signet of Rage
    (887, 2.32),  // Signet of Rejuvenation
    (944, 0.56),  // Signet of Strength
    (951, 0.44),  // Siphon Speed
    (827, 1.64),  // Siphon Strength
    (1084, 1.5),  // Sliver Armor
    (854, 0.83),  // Snare
    (1151, 8.0),  // Song of the Mists
    (1266, 1.67), // Soothing
    (96, 1.36),   // Soul Feast
    (1130, 2.05), // Spear of Light
    (273, 0.16),  // Spell Breaker
    (957, 1.51),  // Spell Shield
    (461, 0.54),  // Spike Trap
    (919, 0.55),  // Spirit Burn
    (915, 0.28),  // Spirit Light
    (962, 8.0),   // Spirit Transfer
    (792, 0.73),  // Splinter Weapon
    (360, 0.82),  // Staggering Blow
    (1095, 1.2),  // Star Burst
    (880, 0.35),  // Stolen Speed
    (455, 0.42),  // Storm Chaser
    (108, 0.4),   // Suffering
    (341, 1.87),  // Swift Chop
    (1099, 2.38), // Teinai's Crystals
    (1097, 1.36), // Teinai's Prison
    (1081, 5.68), // Teinai's Wind
    (324, 1.31),  // Thrill of Victory
    (424, 3.85),  // Throw Dirt
    (913, 4.04),  // Tranquil Was Tanasen
    (1213, 0.45), // Tranquility
    (946, 0.29),  // Trapper's Focus
    (992, 1.17),  // Triple Chop
    (446, 2.8),   // Troll Unguent
    (110, 0.78),  // Unholy Feast
    (911, 0.69),  // Union
    (783, 1.57),  // Unsuspecting Strike
    (1077, 1.67), // Vampiric Bite
    (153, 3.43),  // Vampiric Gaze
    (866, 0.59),  // Vapor Blade
    (790, 2.5),   // Vengeful Was Khanhei
    (155, 0.14),  // Vile Touch
    (1211, 0.65), // Viper's Nest
    (764, 6.88),  // Wail of Doom
    (794, 6.77),  // Wailing Weapon
    (1255, 0.34), // Wanderlust
    (177, 2.1),   // Ward Against Foes
    (938, 0.21),  // Ward of Stability
    (208, 0.17),  // Water Attunement
    (1268, 1.37), // Weapon of Quickening
    (793, 1.5),   // Weapon of Warding
    (818, 2.77),  // Well of Weariness
    (94, 0.62),   // Well of the Profane
    (1265, 0.22), // Wielder's Boon
    (321, 1.87),  // Wild Blow
    (1022, 0.44), // Wild Strike
    (282, 0.46),  // Word of Healing
];

/// 1 for a skill that nobody has recorded often enough.
pub fn of(skill: u32) -> f32 {
    let its = EAGERNESS.iter().find(|(id, _)| *id == skill);
    its.map_or(1.0, |(_, often)| *often)
}
