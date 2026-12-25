-- Foes that do not behave like most others

CREATE TABLE foe_rival (
    -- Wiki or recorded: foes of an area that fight each other
    id INTEGER PRIMARY KEY,
    location INTEGER NOT NULL REFERENCES location,
    one TEXT NOT NULL COLLATE NOCASE, -- a kind of creature, or what the names of these foes begin with
    other TEXT COLLATE NOCASE, -- the same. Empty: all others there
    hard_only INTEGER NOT NULL DEFAULT 0, -- only in hard mode
    source TEXT NOT NULL -- the page, or 'recorded'
) STRICT;

CREATE TABLE foe_habit (
    -- Wiki: what a foe does in another way than most
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    -- passive: fights only after it was attacked. only_flees: moves only to get out of lasting area damage
    habit TEXT NOT NULL CHECK (habit IN ('passive', 'never_moves', 'only_flees')),
    PRIMARY KEY (foe, habit)
) STRICT, WITHOUT ROWID;

INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Centaur', 'Minotaur', 0, 'https://wiki.guildwars.com/wiki/Anvil_Rock' FROM location WHERE name = 'Anvil Rock';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Charr', 'Hydra', 0, 'https://wiki.guildwars.com/wiki/Dragon''s_Gullet' FROM location WHERE name = 'Dragon''s Gullet';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Charr', 'Hydra', 0, 'https://wiki.guildwars.com/wiki/Flame_Temple_Corridor' FROM location WHERE name = 'Flame Temple Corridor';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Warden', 'Mantis', 0, 'https://wiki.guildwars.com/wiki/Drazach_Thicket' FROM location WHERE name = 'Drazach Thicket';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Warden', 'Mantis', 0, 'https://wiki.guildwars.com/wiki/The_Eternal_Grove' FROM location WHERE name = 'The Eternal Grove';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Heket', 'Harpy', 0, 'https://wiki.guildwars.com/wiki/Forum_Highlands' FROM location WHERE name = 'Forum Highlands';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Stone Summit', 'Pinesoul', 0, 'https://wiki.guildwars.com/wiki/Grenth''s_Footprint' FROM location WHERE name = 'Grenth''s Footprint';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Outcast', 'Fish', 0, 'https://wiki.guildwars.com/wiki/Gyala_Hatchery' FROM location WHERE name = 'Gyala Hatchery';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Outcast', 'Leviathan', 0, 'https://wiki.guildwars.com/wiki/Gyala_Hatchery' FROM location WHERE name = 'Gyala Hatchery';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Fish', 'Leviathan', 0, 'https://wiki.guildwars.com/wiki/Gyala_Hatchery' FROM location WHERE name = 'Gyala Hatchery';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Ice Imp', 'Stonewolf', 0, 'https://wiki.guildwars.com/wiki/Ice_Cliff_Chasms' FROM location WHERE name = 'Ice Cliff Chasms';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Mountain Pinesoul', 'Frost Wurm', 0, 'https://wiki.guildwars.com/wiki/Jaga_Moraine' FROM location WHERE name = 'Jaga Moraine';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Ogre', 'Tengu', 0, 'https://wiki.guildwars.com/wiki/Jaya_Bluffs' FROM location WHERE name = 'Jaya Bluffs';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Avicara', 'Giant', 0, 'https://wiki.guildwars.com/wiki/Mineral_Springs' FROM location WHERE name = 'Mineral Springs';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Avicara', 'Titan', 0, 'https://wiki.guildwars.com/wiki/Mineral_Springs' FROM location WHERE name = 'Mineral Springs';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Afflicted', NULL, 0, 'https://wiki.guildwars.com/wiki/Morostav_Trail' FROM location WHERE name = 'Morostav Trail';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Warden', NULL, 0, 'https://wiki.guildwars.com/wiki/Mourning_Veil_Falls' FROM location WHERE name = 'Mourning Veil Falls';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Mantis', 'Dragon Moss', 0, 'https://wiki.guildwars.com/wiki/Mourning_Veil_Falls' FROM location WHERE name = 'Mourning Veil Falls';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Mantis', 'Undergrowth', 0, 'https://wiki.guildwars.com/wiki/Mourning_Veil_Falls' FROM location WHERE name = 'Mourning Veil Falls';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Modniir', 'Mountain Pinesoul', 0, 'https://wiki.guildwars.com/wiki/Norrhart_Domains' FROM location WHERE name = 'Norrhart Domains';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Kappa', 'Crimson Skull', 0, 'https://wiki.guildwars.com/wiki/Panjiang_Peninsula' FROM location WHERE name = 'Panjiang Peninsula';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Am Fah', 'Jade Brotherhood', 0, 'https://wiki.guildwars.com/wiki/Pongmei_Valley' FROM location WHERE name = 'Pongmei Valley';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Outcast', NULL, 0, 'https://wiki.guildwars.com/wiki/Rhea''s_Crater' FROM location WHERE name = 'Rhea''s Crater';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'White Mantle', 'Skeleton', 0, 'https://wiki.guildwars.com/wiki/Riverside_Province' FROM location WHERE name = 'Riverside Province';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'White Mantle', 'Zombie', 0, 'https://wiki.guildwars.com/wiki/Riverside_Province' FROM location WHERE name = 'Riverside Province';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'White Mantle', 'Ghost', 0, 'https://wiki.guildwars.com/wiki/Riverside_Province' FROM location WHERE name = 'Riverside Province';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Afflicted', NULL, 0, 'https://wiki.guildwars.com/wiki/Silent_Surf' FROM location WHERE name = 'Silent Surf';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Outcast', NULL, 0, 'https://wiki.guildwars.com/wiki/Silent_Surf' FROM location WHERE name = 'Silent Surf';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Kappa', 'Mantid', 1, 'https://wiki.guildwars.com/wiki/Sunqua_Vale' FROM location WHERE name = 'Sunqua Vale';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Ogre', 'Tengu', 0, 'https://wiki.guildwars.com/wiki/Sunqua_Vale' FROM location WHERE name = 'Sunqua Vale';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Avicara', 'Stone Summit', 0, 'https://wiki.guildwars.com/wiki/Tasca''s_Demise' FROM location WHERE name = 'Tasca''s Demise';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Centaur', 'Dwarf', 0, 'https://wiki.guildwars.com/wiki/Traveler''s_Vale' FROM location WHERE name = 'Traveler''s Vale';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Ice Imp', 'Centaur', 0, 'https://wiki.guildwars.com/wiki/Varajar_Fells' FROM location WHERE name = 'Varajar Fells';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Skelk', 'Quetzal', 0, 'https://wiki.guildwars.com/wiki/Verdant_Cascades' FROM location WHERE name = 'Verdant Cascades';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Destroyer', NULL, 0, 'https://wiki.guildwars.com/wiki/A_Gate_Too_Far' FROM location WHERE name = 'A Gate Too Far';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Destroyer', 'Charr', 0, 'https://wiki.guildwars.com/wiki/Assault_on_the_Stronghold' FROM location WHERE name = 'Assault on the Stronghold';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Kappa', 'Mantid', 1, 'recorded' FROM location WHERE name = 'Kinya Province';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Kappa', 'Crimson Skull', 0, 'recorded' FROM location WHERE name = 'Kinya Province';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Naga', 'Crimson Skull', 0, 'recorded' FROM location WHERE name = 'Haiju Lagoon';
INSERT INTO foe_rival (location, one, other, hard_only, source) SELECT id, 'Oni', 'Kappa', 0, 'recorded' FROM location WHERE name = 'Haiju Lagoon';

INSERT INTO foe_habit (foe, habit)
SELECT foe.id, column3 FROM (VALUES
    (2187, 'Siege Wurm', 'never_moves'),
    (2268, 'Snow Wurm', 'never_moves'),
    (556, 'Crag Behemoth', 'never_moves'),
    (244, 'Blooming Nettle', 'never_moves'),
    (952, 'Fungal Bloom', 'never_moves'),
    (1173, 'Icy Stalagmite', 'never_moves'),
    (829, 'Ether Seal', 'never_moves'),
    (2556, 'Torment Claw', 'never_moves'),
    (1840, 'Plague Worm', 'never_moves'),
    (662, 'Destroyer of Lives', 'never_moves'),
    (307, 'Brooding Thorns', 'only_flees'),
    (314, 'Burning Brush', 'only_flees'),
    (373, 'Chained Cleric', 'only_flees'),
    (211, 'Becalmed Djinn', 'passive'),
    (975, 'Gargoyle', 'passive'),
    (1967, 'River Skale Queen', 'passive'),
    (1968, 'River Skale Tad', 'passive'),
    (1840, 'Plague Worm', 'passive')
) JOIN foe ON foe.id = column1 AND foe.name = column2;
