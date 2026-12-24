-- The own side of a fight: what consumables give, and how the party of the recordings walked, stood and used its skills. Which
-- bots play which build is in the bots. No names of characters or heroes are in here

CREATE TABLE consumable (
    -- Wiki: what one can use to be stronger for a while. By the effect, which is what a recording shows
    game_skill INTEGER PRIMARY KEY REFERENCES game_skill, -- the effect
    item TEXT NOT NULL, -- one item that gives it. Others can give the same, also for longer
    minutes INTEGER NOT NULL, -- with this item
    whole_party INTEGER NOT NULL, -- 0: only for the character who uses it, and not for the heroes
    source TEXT NOT NULL
) STRICT;

CREATE TABLE consumable_effect (
    -- what is in the same words as in skill_effect
    game_skill INTEGER NOT NULL REFERENCES consumable ON DELETE CASCADE,
    what TEXT NOT NULL,
    amount INTEGER NOT NULL, -- percent for faster_... and immune, points for all others
    of TEXT, -- to what it is immune
    PRIMARY KEY (game_skill, what)
) STRICT, WITHOUT ROWID;

CREATE TABLE party_visit (
    -- a stay that is in the tables below: none counts twice
    recording TEXT PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_build (
    -- Recorded: a skill bar that somebody of the party had in a fight
    id INTEGER PRIMARY KEY,
    is_hero INTEGER NOT NULL, -- 0: the player, so a bot or the user chose the skills
    profession TEXT REFERENCES profession,
    secondary TEXT REFERENCES profession,
    skills TEXT NOT NULL, -- numbers of the game in the order of the bar, 0 for an empty place
    fight_seconds REAL NOT NULL, -- of all recordings together. A fight ends when nobody was hit for 8 s
    attacks INTEGER NOT NULL, -- with the weapon, begun in these seconds
    UNIQUE (is_hero, profession, secondary, skills)
) STRICT;

CREATE TABLE seen_build_skill (
    -- how often it used a skill. fight_seconds / in_fights is the usual time between two uses
    build INTEGER NOT NULL REFERENCES seen_build ON DELETE CASCADE,
    game_skill INTEGER NOT NULL REFERENCES game_skill,
    in_fights INTEGER NOT NULL,
    outside INTEGER NOT NULL,
    PRIMARY KEY (build, game_skill)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_build_rank (
    -- Recorded: ranks with runes and headgear. The highest one is with consumables, if there were some
    build INTEGER NOT NULL REFERENCES seen_build ON DELETE CASCADE,
    attribute TEXT NOT NULL REFERENCES attribute,
    lowest INTEGER NOT NULL,
    highest INTEGER NOT NULL,
    PRIMARY KEY (build, attribute)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_build_value (
    -- how often each value was seen, as in seen_value
    build INTEGER NOT NULL REFERENCES seen_build ON DELETE CASCADE,
    measure TEXT NOT NULL REFERENCES measure,
    value INTEGER NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (build, measure, value)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_party_speed (
    -- way per second while walking, by the effects on whoever walked that make faster or slower. Each look counts
    is_hero INTEGER NOT NULL,
    effects TEXT NOT NULL, -- names, sorted. Empty: none, so this is the usual speed
    speed INTEGER NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (is_hero, effects, speed)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_party_effect (
    -- how long effects on the party lasted, also those of foes. That tells the rank with which a foe has used a skill: see
    -- skill_scale. begun counts each of the party
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    hard INTEGER NOT NULL,
    game_skill INTEGER NOT NULL REFERENCES game_skill,
    seconds INTEGER NOT NULL,
    begun INTEGER NOT NULL,
    PRIMARY KEY (map, hard, game_skill, seconds)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_spirit (
    -- the spirits of the party. fight_seconds / attacks is the time between two attacks, with the time in which it had no target
    model INTEGER NOT NULL,
    level INTEGER NOT NULL,
    max_health INTEGER, -- the highest one. Nothing: never seen
    attack INTEGER REFERENCES game_skill, -- what it attacks with. Nothing: it does not
    attacks INTEGER NOT NULL,
    fight_seconds REAL NOT NULL, -- that it was in sight and alive in a fight, of all spirits together
    PRIMARY KEY (model, level)
) STRICT, WITHOUT ROWID;

CREATE TABLE foe_rank (
    -- by hand, worked out from recordings where the wiki has no rank for a level: a guess. why says from what
    seen_foe INTEGER NOT NULL, -- its number in the game
    level INTEGER NOT NULL,
    attribute TEXT NOT NULL,
    rank INTEGER NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (seen_foe, level, attribute)
) STRICT, WITHOUT ROWID;

INSERT INTO measure (name, meaning) VALUES
    ('energy', 'percent of the energy that was left when it began to use a skill, in steps of 10'),
    ('from_player', 'distance of a hero to the player in a fight, in steps of 50. Each look counts');

INSERT OR IGNORE INTO game_skill (id, name) VALUES
    (2520, 'Armor of Salvation (item effect)'), (2521, 'Grail of Might (item effect)'),
    (2522, 'Essence of Celerity (item effect)'), (1934, 'Golden Egg (skill)'), (1945, 'Birthday Cupcake (skill)'),
    (2604, 'Candy Corn (skill)'), (2605, 'Candy Apple (skill)'), (2649, 'Pie Induced Ecstasy'), (3174, 'Well-Supplied'),
    (2971, 'Blue Rock Candy Rush'), (2972, 'Green Rock Candy Rush'), (2973, 'Red Rock Candy Rush'),
    (1682, 'Pahnai Salad (item effect)');

INSERT INTO consumable (game_skill, item, minutes, whole_party, source) VALUES
    (2520, 'Armor of Salvation', 30, 1, 'https://wiki.guildwars.com/wiki/List_of_consumables/Campaign'),
    (2521, 'Grail of Might', 30, 1, 'https://wiki.guildwars.com/wiki/List_of_consumables/Campaign'),
    (2522, 'Essence of Celerity', 30, 1, 'https://wiki.guildwars.com/wiki/Essence_of_Celerity_(item_effect)'),
    (1934, 'Golden Egg', 5, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (1945, 'Birthday Cupcake', 10, 0, 'https://wiki.guildwars.com/wiki/Birthday_Cupcake_(skill)'),
    (2604, 'Candy Corn', 10, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (2605, 'Candy Apple', 10, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (2649, 'Slice of Pumpkin Pie', 10, 0, 'https://wiki.guildwars.com/wiki/Pie_Induced_Ecstasy'),
    (3174, 'War Supplies', 5, 0, 'https://wiki.guildwars.com/wiki/Well-Supplied'),
    (2971, 'Blue Rock Candy', 20, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (2972, 'Green Rock Candy', 10, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (2973, 'Red Rock Candy', 30, 0, 'https://wiki.guildwars.com/wiki/Sweet'),
    (1682, 'Pahnai Salad', 10, 0, 'https://wiki.guildwars.com/wiki/List_of_consumables/Campaign');

INSERT INTO consumable_effect (game_skill, what, amount, of) VALUES
    (2520, 'armor', 10, NULL), (2520, 'health_regeneration', 1, NULL), (2520, 'less_damage_taken', 5, NULL),
    (2520, 'immune', 50, 'critical hits'),
    (2521, 'max_health', 100, NULL), (2521, 'max_energy', 10, NULL), (2521, 'ranks', 1, NULL),
    (2522, 'faster_move', 20, NULL), (2522, 'faster_attack', 20, NULL), (2522, 'faster_casting', 20, NULL),
    (2522, 'faster_recharge', 20, NULL),
    (1934, 'ranks', 1, NULL), (2604, 'ranks', 1, NULL),
    (1945, 'faster_move', 25, NULL), (1945, 'max_health', 100, NULL), (1945, 'max_energy', 10, NULL),
    (2605, 'max_health', 100, NULL), (2605, 'max_energy', 10, NULL),
    (2649, 'faster_attack', 25, NULL), (2649, 'faster_casting', 15, NULL),
    (3174, 'armor', 5, NULL), (3174, 'health_regeneration', 1, NULL),
    (2971, 'faster_move', 25, NULL), (2971, 'faster_attack', 25, NULL), (2971, 'faster_casting', 20, NULL),
    (2972, 'faster_move', 15, NULL), (2972, 'faster_attack', 15, NULL), (2972, 'faster_casting', 15, NULL),
    (2973, 'faster_move', 33, NULL), (2973, 'faster_attack', 33, NULL), (2973, 'faster_casting', 25, NULL),
    (1682, 'max_health', 20, NULL);

INSERT INTO rule (name, value) VALUES
    ('move_speed', '288 per second. Measured'),
    ('fastest_move_percent', '134 of the usual speed, however many effects make faster. Measured');

-- Each is the rank at which skill_scale has just this duration. Where two ranks have it, the higher one
INSERT INTO foe_rank (seen_foe, level, attribute, rank, why) VALUES
    (3950, 22, 'Illusion Magic', 18, 'Crippling Anguish lasted 23 s in Sunqua Vale'),
    (3958, 22, 'Marksmanship', 20, 'The bleeding of Melandru''s Shot lasted 32 s in Sunqua Vale and on Panjiang Peninsula'),
    (3991, 23, 'Channeling Magic', 20, 'The Cracked Armor of Spirit Rift lasted 26 s on Panjiang Peninsula'),
    (3988, 23, 'Water Magic', 18, 'Teinai''s Prison lasted 9 s on Panjiang Peninsula. 17 fits as well'),
    (3945, 23, 'Deadly Arts', 18, 'Scorpion Wire lasted 22 s on Panjiang Peninsula, seen once. 17 fits as well');
