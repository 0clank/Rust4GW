-- What the game gives every character, whatever it wears: the editor for builds and the simulation go by the same numbers

CREATE TABLE character_level (
    -- Wiki: what the player and heroes have at a level by themselves, without morale. What a level means for foes is in level
    level INTEGER PRIMARY KEY,
    health INTEGER NOT NULL,
    energy INTEGER NOT NULL,
    energy_regeneration INTEGER NOT NULL, -- arrows
    attribute_points INTEGER NOT NULL, -- all up to this level
    attribute_points_with_quests INTEGER NOT NULL -- and with both quests for 15 more, which one can do before level 20
) STRICT;

INSERT INTO character_level
    WITH RECURSIVE counted (level) AS (SELECT 1 UNION ALL SELECT level + 1 FROM counted WHERE level < 20),
    points AS (
        -- 5 for each of the levels 2 to 10, 10 up to 15, and 15 up to 20
        SELECT level, 5 * min(level - 1, 9) + 10 * min(max(level - 10, 0), 5) + 15 * max(level - 15, 0) AS points FROM counted
    )
    SELECT level, 80 + 20 * level, 20, 2, points, points + 30 FROM points;

INSERT INTO note (about, text) VALUES
    ('character_level', 'From https://wiki.guildwars.com/wiki/Health and https://wiki.guildwars.com/wiki/Energy'),
    ('character_level', 'The attribute points are from https://guildwars.fandom.com/wiki/Attribute_Point');

CREATE TABLE attribute_cost (
    -- Wiki: how many attribute points each rank costs. No rank above these can be bought
    rank INTEGER PRIMARY KEY,
    points INTEGER NOT NULL -- only for this rank, on top of those below it
) STRICT;

INSERT INTO attribute_cost VALUES
    (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6), (7, 7), (8, 9), (9, 11), (10, 13), (11, 16), (12, 20);

INSERT INTO note (about, text) VALUES ('attribute_cost', 'From https://wiki.guildwars.com/wiki/Attribute_point');

INSERT INTO rule VALUES
    ('energy_of_energy_storage', '3'), -- for each rank: https://wiki.guildwars.com/wiki/Energy_Storage
    ('highest_rank', '20'); -- of an attribute, however much runes, headgear and food add

CREATE TABLE title_rank (
    -- Titles that PvE-only skills go by, like attributes
    title TEXT PRIMARY KEY REFERENCES attribute,
    highest INTEGER NOT NULL, -- Wiki
    of_player INTEGER NOT NULL, -- what the simulated player has if nobody says it
    source TEXT NOT NULL -- of that one
) STRICT, WITHOUT ROWID;

-- An empty database has no attributes, weapons and skills yet
INSERT INTO title_rank
    WITH known (title, highest, of_player, source) AS (VALUES
        ('Allegiance rank', 12, 4, 'Recorded: Summon Spirits always gave the 87 health of this rank'),
        ('Asura rank', 10, 5, 'A guess, like that of the Sunspears'),
        ('Deldrimor rank', 10, 5, 'A guess, like that of the Sunspears'),
        ('Ebon Vanguard rank', 10, 5, 'A guess, like that of the Sunspears'),
        ('Lightbringer rank', 8, 5, 'A guess, like that of the Sunspears'),
        ('Norn rank', 10, 1, 'Recorded: 3,979 points'),
        ('Sunspear rank', 10, 5, 'Recorded'))
    SELECT known.* FROM known JOIN attribute ON attribute.name = known.title;

INSERT INTO note (about, text) VALUES ('title_rank', 'The highest ranks are from https://wiki.guildwars.com/wiki/Title and the pages of the titles');

CREATE TABLE blessing (
    -- Wiki: what a blessing of a side gives the player, who keeps it after dying. Of each side only one counts
    game_skill INTEGER PRIMARY KEY REFERENCES game_skill, -- the effect
    side TEXT NOT NULL CHECK (side IN ('kurzick', 'luxon')),
    health INTEGER NOT NULL,
    health_regeneration INTEGER NOT NULL -- arrows
) STRICT;

INSERT INTO blessing
    WITH known (game_skill, side) AS (VALUES (593, 'kurzick'), (912, 'kurzick'), (1946, 'luxon'), (1947, 'luxon'))
    SELECT known.game_skill, known.side, 25, 3 FROM known JOIN game_skill ON game_skill.id = known.game_skill;

INSERT INTO note (about, text) VALUES
    ('blessing', 'From https://wiki.guildwars.com/wiki/Blessing and https://wiki.guildwars.com/wiki/Blessing_of_the_Luxons');

CREATE TABLE weapon_attribute (
    -- Wiki: each attribute that a weapon, shield or focus of a type can need. Damage and critical hits go by the rank in it
    weapon TEXT NOT NULL REFERENCES weapon,
    attribute TEXT NOT NULL REFERENCES attribute,
    is_anniversary INTEGER NOT NULL, -- 1: only the anniversary weapon of this type needs it
    damage_type TEXT REFERENCES damage_type, -- of most that need it. Nothing: that of weapon_damage_type, or no damage
    PRIMARY KEY (weapon, attribute)
) STRICT, WITHOUT ROWID;

INSERT INTO weapon_attribute SELECT name, attribute, 0, NULL FROM weapon WHERE attribute IS NOT NULL;

INSERT INTO weapon_attribute
    SELECT weapon.name, attribute.name, 0, NULL FROM weapon JOIN attribute
    ON attribute.name IN ('Strength', 'Tactics', 'Command', 'Motivation') WHERE weapon.name = 'shield';

INSERT INTO weapon_attribute
    SELECT weapon.name, attribute.name, 0, CASE
        WHEN weapon.name = 'focus' THEN NULL
        WHEN attribute.name IN ('Healing Prayers', 'Protection Prayers', 'Smiting Prayers') THEN 'holy'
        WHEN attribute.name IN ('Fire Magic', 'Divine Favor') THEN 'fire'
        WHEN attribute.name IN ('Water Magic', 'Death Magic') THEN 'cold'
        WHEN attribute.name IN ('Air Magic', 'Channeling Magic', 'Spawning Power') THEN 'lightning'
        WHEN attribute.name = 'Earth Magic' THEN 'earth'
        WHEN attribute.profession = 'mesmer' OR attribute.name = 'Energy Storage' THEN 'chaos'
        ELSE 'dark' END
    FROM weapon JOIN attribute ON attribute.profession IN ('elementalist', 'mesmer', 'monk', 'necromancer', 'ritualist')
    WHERE weapon.name IN ('wand', 'staff', 'focus');

INSERT INTO weapon_attribute
    WITH known (weapon, attribute, damage_type) AS (VALUES
        ('axe', 'Energy Storage', 'cold'), ('daggers', 'Leadership', NULL), ('flatbow', 'Spawning Power', NULL),
        ('hammer', 'Divine Favor', 'holy'), ('scythe', 'Soul Reaping', 'dark'), ('shield', 'Fast Casting', NULL),
        ('shortbow', 'Critical Strikes', NULL), ('spear', 'Strength', NULL), ('staff', 'Mysticism', 'holy'),
        ('sword', 'Expertise', NULL))
    SELECT known.weapon, known.attribute, 1, known.damage_type FROM known
    JOIN weapon ON weapon.name = known.weapon JOIN attribute ON attribute.name = known.attribute;

INSERT INTO note (about, text) VALUES
    ('weapon_attribute', 'From https://wiki.guildwars.com/wiki/Wand and https://wiki.guildwars.com/wiki/Staff. Some of Curses, Energy Storage and all four of the ritualist do another kind of damage'),
    ('weapon_attribute', 'From https://wiki.guildwars.com/wiki/Shield'),
    ('weapon_attribute', 'The anniversary weapons are from https://wiki.guildwars.com/wiki/Anniversary_weapon and the page of each');
