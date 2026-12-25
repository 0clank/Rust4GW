-- What the ground of a map does to those who are on it, such as ice, water or gas, and where that is

CREATE TABLE ground_effect (
    -- Wiki: a kind of ground, by the effect that a recording shows
    game_skill INTEGER PRIMARY KEY REFERENCES game_skill, -- the effect
    lasts REAL, -- seconds after it was given the last time. Nothing: it ends when one leaves the place
    every REAL, -- it is only given each time so many seconds have passed. Nothing: all the time
    only_standing INTEGER NOT NULL DEFAULT 0, -- 1: not to somebody who moves at that moment
    for_whom TEXT NOT NULL DEFAULT 'all' CHECK (for_whom IN ('all', 'party', 'party and pets', 'no minions')),
    note TEXT, -- where recordings and the wiki are not the same, or what is not known
    source TEXT NOT NULL
) STRICT;

CREATE TABLE ground_effect_does (
    -- what is in the same words as in skill_effect, and so is starts_on. Without starts_on, it is so all the time
    game_skill INTEGER NOT NULL REFERENCES ground_effect ON DELETE CASCADE,
    place INTEGER NOT NULL,
    what TEXT NOT NULL,
    amount REAL NOT NULL, -- percent for moves_at, slower, longer and less, seconds for a condition, points for all others
    of TEXT, -- which condition, or what stays longer
    starts_on TEXT,
    PRIMARY KEY (game_skill, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE ground_effect_place (
    -- Where it is on a map. With a radius it is a circle. Without one it is all of the terrain in ground.db that is between low
    -- and high and can be reached from x, y without leaving these heights, such as a lake. Without x and y it is all between them
    id INTEGER PRIMARY KEY,
    map INTEGER NOT NULL, -- the number of the game, as in map_place of ground.db
    game_skill INTEGER NOT NULL REFERENCES ground_effect ON DELETE CASCADE,
    x INTEGER,
    y INTEGER,
    radius INTEGER,
    low INTEGER, -- the terrain is at least so high. Nothing: however deep
    high INTEGER,
    is_guess INTEGER NOT NULL DEFAULT 0, -- 1: nobody has seen it there in a recording
    source TEXT NOT NULL,
    CHECK ((x IS NULL) = (y IS NULL)),
    CHECK ((radius IS NULL) <> (low IS NULL AND high IS NULL)),
    CHECK (radius IS NULL OR x IS NOT NULL)
) STRICT;
CREATE INDEX ground_effect_place_by_map ON ground_effect_place (map);

CREATE TABLE ground_effect_area (
    -- Wiki: a location that has it somewhere, or a region in which some areas have it. Guild halls and arenas are left out
    id INTEGER PRIMARY KEY,
    game_skill INTEGER NOT NULL REFERENCES ground_effect ON DELETE CASCADE,
    location INTEGER REFERENCES location,
    region INTEGER REFERENCES region,
    CHECK ((location IS NULL) <> (region IS NULL))
) STRICT;

CREATE VIEW ground_effect_missing AS
    -- areas where the wiki knows an effect of the ground, or that are in a region with it, and nobody knows the place yet, or only by a guess
    SELECT DISTINCT game_skill.name AS effect, location.name AS area, known.region IS NOT NULL AS maybe
    FROM ground_effect_area AS known
    JOIN game_skill ON game_skill.id = known.game_skill
    JOIN location ON location.id = known.location
        OR location.id IN (SELECT area.location FROM area WHERE area.region = known.region)
    WHERE NOT EXISTS (
        SELECT 1 FROM ground_effect_place AS place JOIN map ON map.id = place.map
        WHERE place.game_skill = known.game_skill AND map.location = location.id AND NOT place.is_guess
    );

INSERT OR IGNORE INTO game_skill (id, name) VALUES
    (491, 'Fount Of Maguuma'), (492, 'Healing Fountain'), (493, 'Icy Ground'), (496, 'Quicksand (environment effect)'), (500, 'Tar'),
    (585, 'Swamp Water'), (1104, 'Miasma'), (1105, 'Acid Trap'), (1280, 'Blessed Water'), (1281, 'Defiled Water'),
    (1282, 'Stone Spores'), (1287, 'Haiju Lagoon Water'), (1304, 'Spiked Coral'), (1384, 'Sulfurous Haze'), (1873, 'Corrupted Lands'),
    (2019, 'Burning Ground'), (2346, 'Lava Ground'), (2698, 'Corrupted Haiju Lagoon Water');

INSERT INTO ground_effect (game_skill, lasts, every, only_standing, for_whom, note, source) VALUES
    (491, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Health_regeneration'),
    (492, NULL, NULL, 0, 'all', 'The wiki page with its places could not be read', 'https://wiki.guildwars.com/wiki/Health_regeneration'),
    (493, 5, 2, 1, 'all', 'The wiki says 70% slower. All recorded ones moved with 72 of 288, so 75%, and nothing made them faster',
        'https://wiki.guildwars.com/wiki/Icy_Ground'),
    (496, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Quicksand_(environment_effect)'),
    (500, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Tar'),
    (585, NULL, NULL, 0, 'party and pets', NULL, 'https://wiki.guildwars.com/wiki/Swamp_Water'),
    (1104, 15, NULL, 0, 'party', 'The wiki says that it spreads between creatures of the same kind. In a recording it did not: 15 times somebody without it stood within 120 of a human who had it, for 1 to 8 s, and none got it. No foe showed the loss of 5',
        'https://wiki.guildwars.com/wiki/Miasma'),
    (1105, NULL, NULL, 0, 'all', 'Touching the right vase turns it off', 'https://wiki.guildwars.com/wiki/Acid_Trap'),
    (1280, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Blessed_Water'),
    (1281, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Defiled_Water'),
    (1282, 10, NULL, 0, 'all', 'Outside of arenas it goes on and off. How fast is not known', 'https://wiki-en.guildwars.com/wiki/Stone_Spores'),
    (1287, NULL, NULL, 0, 'all', 'Shown for 10 s, but it ends on the way out. After 10 s on the same spot it is gone for about 1 s',
        'https://wiki.guildwars.com/wiki/Haiju_Lagoon_Water'),
    (1304, NULL, NULL, 0, 'all', NULL, 'https://wiki.guildwars.com/wiki/Spiked_Coral'),
    (1384, NULL, 2, 0, 'party', 'Whoever is still there at the next time dies, without a death penalty. Not those in a wurm',
        'https://wiki.guildwars.com/wiki/Sulfurous_Haze'),
    (1873, NULL, NULL, 0, 'party', NULL, 'https://wiki.guildwars.com/wiki/Corrupted_Lands'),
    (2019, NULL, NULL, 0, 'no minions', 'The wiki does not say how long it burns, so 3 s as in lava', 'https://wiki.guildwars.com/wiki/Burning_Ground'),
    (2346, NULL, NULL, 0, 'no minions', 'The lava in the Fissure of Woe does nothing', 'https://wiki.guildwars.com/wiki/Lava_Pool'),
    (2698, NULL, NULL, 0, 'all', 'Instead of the other one during the quest Cleansing Haiju Lagoon',
        'https://wiki.guildwars.com/wiki/Corrupted_Haiju_Lagoon_Water');

INSERT INTO ground_effect_does (game_skill, place, what, amount, of, starts_on) VALUES
    (491, 1, 'health_regeneration', 1, NULL, NULL),
    (492, 1, 'health_regeneration', 3, NULL, NULL),
    (493, 1, 'moves_at', 25, NULL, NULL),
    (496, 1, 'slower_move', 15, NULL, NULL), (496, 2, 'energy_loss', 1, NULL, 'attack or skill used'),
    (500, 1, 'slower_move', 30, NULL, NULL),
    (585, 1, 'health_regeneration', -1, NULL, NULL),
    (1104, 1, 'health_regeneration', -5, NULL, NULL),
    (1105, 1, 'health_loss', 20, NULL, 'each second'),
    (1280, 1, 'longer_effects', 20, 'enchantments', NULL),
    (1281, 1, 'longer_effects', 20, 'conditions', NULL),
    (1282, 1, 'damage_percent', -33, NULL, NULL), (1282, 2, 'less_healing', 33, NULL, NULL), (1282, 3, 'ranks', -2, NULL, NULL),
    (1287, 1, 'heal', 25, NULL, 'skill used'),
    (1304, 1, 'slower_move', 10, NULL, NULL), (1304, 2, 'health_loss', 25, NULL, 'each second while moving'),
    (1384, 1, 'dies', 1, NULL, 'second time'),
    (1873, 1, 'health_regeneration', -1, NULL, NULL),
    (2019, 1, 'condition', 3, 'burning', NULL),
    (2346, 1, 'condition', 3, 'burning', NULL), (2346, 2, 'condition', 3, 'crippled', NULL),
    (2698, 1, 'health_loss', 25, NULL, 'skill used');

INSERT INTO ground_effect_place (id, map, game_skill, x, y, low, high, is_guess, source) VALUES
    (1, 196, 493, 4000, -2000, 3365, 3385, 0, 'Two recordings: 111 of the 117 times that somebody got it were on this frozen lake'),
    (2, 237, 1287, -4300, 3870, NULL, 20, 0, 'A recording: with this, 98% of all moments of the party are right. The ponds in the north and in the east do nothing'),
    (3, 46, 491, NULL, NULL, NULL, 20, 1, 'https://wiki.guildwars.com/wiki/The_Falls says that the water of the area gives it. That the water is this high is known from Haiju Lagoon');

-- The gas, where the party of a recording got it. There is more where it did not go. With these circles, 93% of all moments are right
INSERT INTO ground_effect_place (id, map, game_skill, x, y, radius, source)
SELECT column1, 213, 1104, column2, column3, 150, 'A recording of the mission' FROM (VALUES
    (4, 13050, 10280), (5, 12840, 10430), (6, 12760, 10650), (7, 13240, 7540), (8, 10880, 7300), (9, 8820, 5060),
    (10, 9100, 4870), (11, 8900, 4870), (12, 8300, 5160), (13, 7970, 4890), (14, 6280, -2100), (15, 6020, -2160),
    (16, 6670, -1990), (17, 2840, 6780), (18, 3020, 6630), (19, 2610, 6690), (20, 2300, 6520), (21, 2010, 6330),
    (22, 1780, 5920), (23, 1820, 6260), (24, 1890, 6460), (25, -6250, 9730), (26, -6550, 9510), (27, -6810, 9340),
    (28, -6090, 9840), (29, -7020, 9210), (30, -7170, 9000), (31, -8250, 8260), (32, -10660, 6530), (33, -10220, 6890),
    (34, -11410, 6410), (35, -10800, 4610), (36, -10930, 4900), (37, -10800, 4180), (38, -10720, 3940), (39, -10330, 4040),
    (40, -11190, 3420), (41, -4630, -5090), (42, -4510, -4730), (43, -4390, -4370), (44, -2430, -3310), (45, -2730, -3280),
    (46, -2310, -2990), (47, -2540, -3490), (48, -2140, -3340), (49, 2540, -5180), (50, 2380, -4890), (51, 2760, -5450),
    (52, 3070, -5680), (53, 3280, -5800), (54, 3390, -6220), (55, 3520, -6060), (56, 3000, -6550), (57, 2860, -6800),
    (58, 2640, -7790), (59, 2620, -7500), (60, 2680, -6830), (61, 6800, -2860), (62, 6830, -2630), (63, 6920, -2170),
    (64, 6650, -2400), (65, -8650, 7040), (66, -8320, 6740), (67, -8090, 6540), (68, -7000, 6080), (69, -7260, 5970),
    (70, -6760, 5930), (71, -6960, 5750), (72, -5490, 3180), (73, -9750, 4140), (74, -10140, 4470), (75, -9850, 4410),
    (76, -10260, 4660)
);

INSERT INTO ground_effect_area (game_skill, location)
SELECT known.column1, location.id FROM (VALUES
    (491, 'The Falls'), (491, 'Sage Lands'), (493, 'Jaya Bluffs'), (493, 'Marhan''s Grotto'), (585, 'The Catacombs'), (1104, 'Zen Daijun'),
    (1105, 'Raisu Palace'), (1287, 'Haiju Lagoon'), (1873, 'Remains of Sahlahja'),
    (2019, 'Sacnoth Valley'), (2019, 'Catacombs of Kathandrax'), (2019, 'Cathedral of Flames'), (2019, 'Heart of the Shiverpeaks'),
    (2019, 'Rragar''s Menagerie'), (2019, 'Shards of Orr'), (2019, 'Slavers'' Exile'),
    (2346, 'Catacombs of Kathandrax'), (2346, 'Cathedral of Flames'), (2346, 'Rragar''s Menagerie'), (2346, 'Shards of Orr'),
    (2346, 'Slavers'' Exile')
) AS known JOIN location ON location.name = known.column2;

INSERT INTO ground_effect_area (game_skill, region)
SELECT known.column1, region.id FROM (VALUES
    (493, 'Northern Shiverpeaks'), (493, 'Southern Shiverpeaks'), (493, 'Far Shiverpeaks'), (500, 'Ascalon'),
    (1280, 'Echovald Forest'), (1281, 'Echovald Forest'), (1282, 'Echovald Forest'), (1304, 'The Jade Sea'), (1384, 'The Desolation')
) AS known JOIN region ON region.name = known.column2;
