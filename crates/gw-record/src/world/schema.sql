-- The tables of world/world.db. SQLite keeps the comments that are inside of a table, so `mcp sql .schema` shows them.
-- "Wiki" means filled from the Guild Wars Wiki or by hand, and no recording changes it. "Recorded" is worked out from recordings.

-- Lists of names that the others refer to

CREATE TABLE note (
    -- Wiki: what one has to know about a table, and where its numbers are from
    id INTEGER PRIMARY KEY,
    about TEXT NOT NULL, -- the name of a table
    text TEXT NOT NULL
) STRICT;

CREATE TABLE profession (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    armor INTEGER NOT NULL, -- the best of players, the same on each piece
    foe_armor INTEGER NOT NULL -- heroes and foes have 3 for each level and so much more
) STRICT, WITHOUT ROWID;

CREATE TABLE attribute (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    profession TEXT REFERENCES profession, -- nothing for the rank of a title
    is_primary INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE TABLE damage_type (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    kind TEXT NOT NULL CHECK (kind IN ('physical', 'elemental', 'other'))
) STRICT, WITHOUT ROWID;

CREATE TABLE creature (
    -- such as Undead: some skills and weapon mods go by it
    name TEXT PRIMARY KEY COLLATE NOCASE
) STRICT, WITHOUT ROWID;

CREATE TABLE body_part (
    name TEXT PRIMARY KEY,
    place INTEGER NOT NULL UNIQUE,
    hit_percent REAL NOT NULL, -- how often a hit strikes it
    hit_percent_high REAL NOT NULL, -- of a strike that goes high
    hit_percent_low REAL NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE level (
    -- Wiki: what a level means for most foes. Bosses and spirits have other numbers
    level INTEGER PRIMARY KEY,
    health INTEGER NOT NULL,
    more_health_in_hard_mode INTEGER NOT NULL,
    armor INTEGER NOT NULL,
    damage REAL NOT NULL -- what damage that armor lowers is multiplied with, for a target of level 20
) STRICT;

CREATE TABLE rule (
    -- Wiki: how the game counts
    name TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE campaign (
    name TEXT PRIMARY KEY
) STRICT, WITHOUT ROWID;

CREATE TABLE region (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    campaign TEXT NOT NULL REFERENCES campaign,
    UNIQUE (name, campaign)
) STRICT;

CREATE TABLE location (
    -- every map, area, mission, town or quest that something is known about, by its name in the game
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
) STRICT;

-- Skills

CREATE TABLE skill (
    -- Wiki: what a skill costs. What it does is in skill_effect. Times are in seconds
    id INTEGER PRIMARY KEY, -- only of this table. That of the game is in skill_game_id
    name TEXT NOT NULL COLLATE NOCASE,
    list TEXT NOT NULL, -- a profession, common or monster
    profession TEXT REFERENCES profession,
    attribute TEXT REFERENCES attribute,
    type TEXT NOT NULL,
    kind TEXT, -- where it is from if players cannot learn it
    elite INTEGER NOT NULL DEFAULT 0,
    pve_only INTEGER NOT NULL DEFAULT 0,
    energy REAL,
    adrenaline REAL,
    sacrifice REAL, -- percent of the health
    upkeep REAL, -- pips of energy
    overcast REAL,
    activation REAL,
    recharge REAL,
    source TEXT NOT NULL
) STRICT;
CREATE INDEX skill_by_name ON skill (name);

CREATE TABLE game_skill (
    -- a skill as the game has it
    id INTEGER PRIMARY KEY,
    name TEXT
) STRICT;

CREATE TABLE skill_game_id (
    game_skill INTEGER NOT NULL REFERENCES game_skill,
    skill INTEGER NOT NULL REFERENCES skill ON DELETE CASCADE,
    sure INTEGER NOT NULL DEFAULT 1, -- 0: the game has several with this name, and it is not known which one it is
    PRIMARY KEY (game_skill, skill)
) STRICT, WITHOUT ROWID;
CREATE INDEX skill_game_id_by_skill ON skill_game_id (skill);

CREATE TABLE skill_needs (
    skill INTEGER NOT NULL REFERENCES skill ON DELETE CASCADE,
    needs TEXT NOT NULL, -- what has to come before, such as a lead attack. One of them is enough
    PRIMARY KEY (skill, needs)
) STRICT, WITHOUT ROWID;

CREATE TABLE skill_scale (
    -- a number of a skill that grows with an attribute
    id INTEGER PRIMARY KEY,
    skill INTEGER NOT NULL REFERENCES skill ON DELETE CASCADE,
    name TEXT NOT NULL,
    attribute TEXT, -- if it grows with another one than that of the skill
    UNIQUE (skill, name)
) STRICT;

CREATE TABLE skill_scale_value (
    scale INTEGER NOT NULL REFERENCES skill_scale ON DELETE CASCADE,
    rank INTEGER NOT NULL, -- above the highest one the value stays the same
    value REAL NOT NULL,
    PRIMARY KEY (scale, rank)
) STRICT, WITHOUT ROWID;

CREATE TABLE skill_effect (
    -- Wiki: one thing that a skill does. Its numbers are in skill_effect_number
    id INTEGER PRIMARY KEY,
    skill INTEGER NOT NULL REFERENCES skill ON DELETE CASCADE,
    place INTEGER NOT NULL,
    what TEXT NOT NULL,
    less INTEGER NOT NULL DEFAULT 0, -- 1: the amount is taken away
    of TEXT, -- which condition, attribute, creature and so on
    damage_type TEXT REFERENCES damage_type,
    ignores_armor INTEGER NOT NULL DEFAULT 0,
    target TEXT, -- the target of the skill if there is nothing
    area TEXT,
    around TEXT,
    starts_on TEXT, -- at once if there is nothing
    only_if TEXT,
    text TEXT,
    UNIQUE (skill, place)
) STRICT;
CREATE INDEX skill_effect_by_what ON skill_effect (what);

CREATE TABLE skill_effect_number (
    -- a number of an effect, always the same or one that grows. skill_number has both together
    effect INTEGER NOT NULL REFERENCES skill_effect ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name IN ('amount', 'lasts', 'chance', 'times', 'targets', 'level')),
    value REAL,
    scale INTEGER REFERENCES skill_scale,
    PRIMARY KEY (effect, name),
    CHECK ((value IS NULL) <> (scale IS NULL))
) STRICT, WITHOUT ROWID;
CREATE INDEX skill_effect_number_by_scale ON skill_effect_number (scale);

CREATE TABLE skill_effect_against (
    -- the effect is only for targets that are one of these
    effect INTEGER NOT NULL REFERENCES skill_effect ON DELETE CASCADE,
    place INTEGER NOT NULL,
    against TEXT NOT NULL,
    PRIMARY KEY (effect, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE skill_strong_against (
    -- foes that are weak to a kind of damage, are a kind of creature, or are in a state such as burning
    skill INTEGER NOT NULL REFERENCES skill ON DELETE CASCADE,
    place INTEGER NOT NULL,
    weak_to TEXT REFERENCES damage_type,
    creature TEXT REFERENCES creature,
    state TEXT COLLATE NOCASE,
    PRIMARY KEY (skill, place),
    CHECK ((weak_to IS NOT NULL) + (creature IS NOT NULL) + (state IS NOT NULL) = 1)
) STRICT, WITHOUT ROWID;
CREATE INDEX skill_by_weak_to ON skill_strong_against (weak_to);
CREATE INDEX skill_by_creature ON skill_strong_against (creature);
CREATE INDEX skill_by_state ON skill_strong_against (state);

-- Foes and where they are, by the wiki

CREATE TABLE foe (
    -- Wiki: a kind of foe. What was measured is in seen_foe
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    model INTEGER UNIQUE, -- the number of the kind in the game, if it is known
    profession TEXT REFERENCES profession,
    creature TEXT REFERENCES creature,
    boss INTEGER NOT NULL DEFAULT 0, -- hits twice as hard and is twice as fast with skills in most campaigns
    fleshy INTEGER, -- 0: no bleeding, poison or disease, and no corpse to use
    armor INTEGER, -- against all damage that is not in foe_armor
    note TEXT,
    source TEXT NOT NULL UNIQUE
) STRICT;
CREATE INDEX foe_by_name ON foe (name);
CREATE INDEX foe_by_profession ON foe (profession);
CREATE INDEX foe_by_creature ON foe (creature);

CREATE TABLE foe_level (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    place INTEGER NOT NULL,
    normal INTEGER NOT NULL,
    hard INTEGER,
    PRIMARY KEY (foe, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE foe_location (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    location INTEGER NOT NULL REFERENCES location,
    PRIMARY KEY (foe, location)
) STRICT, WITHOUT ROWID;
CREATE INDEX foe_by_location ON foe_location (location);

CREATE TABLE foe_attribute (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    attribute TEXT NOT NULL REFERENCES attribute,
    hard INTEGER NOT NULL, -- 1: in hard mode
    rank INTEGER NOT NULL,
    PRIMARY KEY (foe, attribute, hard)
) STRICT, WITHOUT ROWID;

CREATE TABLE foe_armor (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    damage_type TEXT NOT NULL REFERENCES damage_type,
    armor INTEGER NOT NULL, -- can be below 0
    PRIMARY KEY (foe, damage_type)
) STRICT, WITHOUT ROWID;

CREATE TABLE foe_weakness (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    damage_type TEXT NOT NULL REFERENCES damage_type,
    resists INTEGER NOT NULL, -- 0: weak to it, 1: resists it
    PRIMARY KEY (foe, damage_type)
) STRICT, WITHOUT ROWID;
CREATE INDEX foe_by_weakness ON foe_weakness (damage_type, resists);

CREATE TABLE foe_skill (
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    place INTEGER NOT NULL,
    skill INTEGER NOT NULL REFERENCES skill,
    only_if TEXT, -- when it has it, if not always
    PRIMARY KEY (foe, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX foe_by_skill ON foe_skill (skill);

CREATE TABLE boss_place (
    -- gw1-database by build-wars, MIT, of 2019: where a boss stands on the map of the world, and its elite skill
    id INTEGER PRIMARY KEY,
    foe INTEGER REFERENCES foe, -- missing if no page of the wiki has this name
    name TEXT NOT NULL COLLATE NOCASE,
    name_de TEXT NOT NULL COLLATE NOCASE, -- as the German game shows it
    profession TEXT NOT NULL REFERENCES profession,
    elite INTEGER REFERENCES skill,
    continent TEXT NOT NULL,
    region TEXT NOT NULL,
    x INTEGER NOT NULL, -- of the map of the world, not the X and Y of a bot
    y INTEGER NOT NULL
) STRICT;
CREATE INDEX boss_place_by_foe ON boss_place (foe);

CREATE TABLE area (
    -- Wiki: an explorable area, a mission or a dungeon. A mission can have the name of the area it is in
    id INTEGER PRIMARY KEY,
    location INTEGER NOT NULL REFERENCES location,
    page TEXT, -- if the page has another name than the area
    region INTEGER REFERENCES region,
    type TEXT NOT NULL,
    vanquish INTEGER, -- about how many foes have to die
    source TEXT NOT NULL
) STRICT;
CREATE INDEX area_by_location ON area (location);

CREATE TABLE area_exit (
    area INTEGER NOT NULL REFERENCES area ON DELETE CASCADE,
    leads_to INTEGER NOT NULL REFERENCES location,
    PRIMARY KEY (area, leads_to)
) STRICT, WITHOUT ROWID;
CREATE INDEX area_exit_by_goal ON area_exit (leads_to);

CREATE TABLE area_foe (
    id INTEGER PRIMARY KEY,
    area INTEGER NOT NULL REFERENCES area ON DELETE CASCADE,
    foe INTEGER NOT NULL REFERENCES foe,
    name TEXT NOT NULL, -- can be another one than that of the foe
    boss INTEGER NOT NULL DEFAULT 0,
    only_if TEXT -- when it is there, if not always
) STRICT;
CREATE INDEX area_foe_by_area ON area_foe (area);
CREATE INDEX area_foe_by_foe ON area_foe (foe);

CREATE TABLE area_foe_level (
    area_foe INTEGER NOT NULL REFERENCES area_foe ON DELETE CASCADE,
    place INTEGER NOT NULL,
    normal INTEGER NOT NULL,
    hard INTEGER,
    PRIMARY KEY (area_foe, place)
) STRICT, WITHOUT ROWID;

-- Gear. The program gets the upgrades when it is built

CREATE TABLE armor_against (
    -- Wiki: so much more armor against a kind of damage
    profession TEXT NOT NULL REFERENCES profession,
    kind TEXT NOT NULL CHECK (kind IN ('physical', 'elemental')),
    armor INTEGER NOT NULL,
    PRIMARY KEY (profession, kind)
) STRICT, WITHOUT ROWID;

CREATE TABLE armor_piece (
    -- Wiki: what a piece of armor gives besides armor
    profession TEXT NOT NULL REFERENCES profession,
    body_part TEXT NOT NULL REFERENCES body_part,
    health INTEGER NOT NULL DEFAULT 0,
    energy INTEGER NOT NULL DEFAULT 0,
    energy_regeneration INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (profession, body_part)
) STRICT, WITHOUT ROWID;

CREATE TABLE weapon (
    -- Wiki: a kind of weapon, shield or focus, with the best numbers
    name TEXT PRIMARY KEY COLLATE NOCASE,
    kind TEXT NOT NULL, -- upgrades go by it: all bows are bow
    attribute TEXT REFERENCES attribute, -- nothing if it depends on the item
    least_damage INTEGER,
    most_damage INTEGER,
    attack_time REAL, -- seconds
    hands INTEGER NOT NULL,
    range REAL, -- radii of the danger zone, nothing for melee
    flight_time REAL, -- seconds at the full range
    armor INTEGER,
    armor_without_the_ranks INTEGER,
    armor_penetration INTEGER, -- percent
    energy INTEGER,
    least_energy INTEGER,
    faster_recharge_chance INTEGER, -- percent
    least_faster_recharge_chance INTEGER,
    more_targets INTEGER,
    double_strike_percent_per_rank INTEGER
) STRICT, WITHOUT ROWID;

CREATE TABLE weapon_damage_type (
    -- nothing for a weapon if it depends on the item
    weapon TEXT NOT NULL REFERENCES weapon,
    damage_type TEXT NOT NULL REFERENCES damage_type,
    PRIMARY KEY (weapon, damage_type)
) STRICT, WITHOUT ROWID;

CREATE TABLE upgrade (
    -- Wiki: a rune, an insignia or a part of a weapon
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('runes', 'insignias', 'prefixes', 'suffixes', 'inscriptions', 'inherent')),
    name TEXT NOT NULL COLLATE NOCASE,
    profession TEXT REFERENCES profession, -- of runes and insignias. Nothing: for all
    mod TEXT NOT NULL UNIQUE -- its name in the original
) STRICT;
CREATE INDEX upgrade_by_name ON upgrade (name);

CREATE TABLE upgrade_fits (
    upgrade INTEGER NOT NULL REFERENCES upgrade ON DELETE CASCADE,
    place INTEGER NOT NULL,
    weapon_kind TEXT NOT NULL, -- the kind of a weapon, or martial weapon
    PRIMARY KEY (upgrade, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE upgrade_effect (
    id INTEGER PRIMARY KEY,
    upgrade INTEGER NOT NULL REFERENCES upgrade ON DELETE CASCADE,
    place INTEGER NOT NULL,
    what TEXT NOT NULL,
    amount INTEGER, -- nothing if it is in upgrade_effect_piece, or if there is no number
    against TEXT, -- a kind of damage or of creature
    only_if TEXT,
    chance INTEGER, -- percent
    once INTEGER NOT NULL DEFAULT 0, -- 1: only the best one counts
    text TEXT,
    UNIQUE (upgrade, place)
) STRICT;

CREATE TABLE upgrade_effect_of (
    -- the attributes, conditions or kinds of damage that it is for
    effect INTEGER NOT NULL REFERENCES upgrade_effect ON DELETE CASCADE,
    place INTEGER NOT NULL,
    of TEXT NOT NULL,
    PRIMARY KEY (effect, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE upgrade_effect_piece (
    -- the amount if it depends on the piece of armor
    effect INTEGER NOT NULL REFERENCES upgrade_effect ON DELETE CASCADE,
    body_part TEXT NOT NULL REFERENCES body_part,
    amount INTEGER NOT NULL,
    PRIMARY KEY (effect, body_part)
) STRICT, WITHOUT ROWID;

-- Maps and what was seen on them

CREATE TABLE map (
    -- a map by its number in the game
    id INTEGER PRIMARY KEY,
    location INTEGER REFERENCES location
) STRICT;
CREATE INDEX map_by_location ON map (location);

CREATE TABLE map_note (
    -- By hand: a place that other sources name
    id INTEGER PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map,
    what TEXT NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    normal_level INTEGER, -- of the foes there
    hard_level INTEGER,
    source TEXT NOT NULL
) STRICT;
CREATE INDEX map_note_by_map ON map_note (map);

CREATE TABLE ground_piece (
    -- Recorded: walkable ground, as pieces with walls on their left and right
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    place INTEGER NOT NULL,
    plane INTEGER NOT NULL, -- the level, such as a bridge over the ground
    top INTEGER NOT NULL, -- y of the upper side
    top_left INTEGER NOT NULL,
    top_right INTEGER NOT NULL,
    bottom INTEGER NOT NULL,
    bottom_left INTEGER NOT NULL,
    bottom_right INTEGER NOT NULL,
    PRIMARY KEY (map, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE ground_link (
    -- Recorded: pieces between which one can walk, in both directions
    map INTEGER NOT NULL,
    piece INTEGER NOT NULL,
    other INTEGER NOT NULL,
    PRIMARY KEY (map, piece, other),
    FOREIGN KEY (map, piece) REFERENCES ground_piece ON DELETE CASCADE,
    FOREIGN KEY (map, other) REFERENCES ground_piece ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE ground_exit (
    -- Recorded: ways to other maps
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    place INTEGER NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    PRIMARY KEY (map, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE visit (
    -- Recorded: one stay on a map, in the order in which they were added
    id INTEGER PRIMARY KEY,
    recording TEXT NOT NULL UNIQUE, -- made from the time, so that none counts twice. The time cannot be read from it
    map INTEGER NOT NULL REFERENCES map,
    hard INTEGER NOT NULL
) STRICT;
CREATE INDEX visit_by_map ON visit (map);

CREATE TABLE seen_foe (
    -- Recorded: a kind of foe
    model INTEGER PRIMARY KEY, -- its number in the game
    name TEXT COLLATE NOCASE,
    profession TEXT REFERENCES profession,
    secondary TEXT REFERENCES profession,
    boss INTEGER NOT NULL,
    foe INTEGER REFERENCES foe ON DELETE SET NULL -- what the wiki says about it, if only one fits
) STRICT;
CREATE INDEX seen_foe_by_name ON seen_foe (name);
CREATE INDEX seen_foe_by_foe ON seen_foe (foe);

CREATE TABLE seen_stats (
    -- Recorded: apart for each map, mode and level, because the same kind can be stronger elsewhere
    id INTEGER PRIMARY KEY,
    seen_foe INTEGER NOT NULL REFERENCES seen_foe ON DELETE CASCADE,
    map INTEGER NOT NULL REFERENCES map,
    hard INTEGER NOT NULL,
    level INTEGER NOT NULL,
    seen INTEGER NOT NULL,
    died INTEGER NOT NULL,
    UNIQUE (seen_foe, map, hard, level)
) STRICT;
CREATE INDEX seen_stats_by_map ON seen_stats (map);

CREATE TABLE measure (
    -- the names in seen_value
    name TEXT PRIMARY KEY,
    meaning TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_value (
    -- Recorded: how often each value of a number was seen. seen_usual has the most frequent one
    stats INTEGER NOT NULL REFERENCES seen_stats ON DELETE CASCADE,
    measure TEXT NOT NULL REFERENCES measure,
    value TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (stats, measure, value)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_skill (
    -- Recorded: a skill that it used
    stats INTEGER NOT NULL REFERENCES seen_stats ON DELETE CASCADE,
    game_skill INTEGER NOT NULL REFERENCES game_skill,
    times INTEGER NOT NULL, -- those without casting time are often missed
    again_after REAL, -- shortest time in seconds between two uses by the same foe
    PRIMARY KEY (stats, game_skill)
) STRICT, WITHOUT ROWID;

CREATE TABLE spawn_group (
    -- Recorded: foes that stand together, found again in each visit. All that were met on a map: each group once
    id INTEGER PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    number INTEGER NOT NULL, -- on this map
    hard INTEGER NOT NULL,
    x REAL NOT NULL, -- its middle, on average
    y REAL NOT NULL,
    varies REAL NOT NULL, -- how far the middle was from there in a visit, on average
    seen INTEGER NOT NULL, -- in so many visits
    visits INTEGER NOT NULL, -- of so many visits in this mode that came close enough
    UNIQUE (map, number)
) STRICT;

CREATE TABLE spawn_size (
    -- how many foes were seen of a group, and in how many visits so many. Less can mean that a fight began before all were seen
    spawn_group INTEGER NOT NULL REFERENCES spawn_group ON DELETE CASCADE,
    foes INTEGER NOT NULL,
    visits INTEGER NOT NULL,
    PRIMARY KEY (spawn_group, foes)
) STRICT, WITHOUT ROWID;

CREATE TABLE spawn_kind (
    -- which kinds of foes a group had. The game can choose others in each visit. count / spawn_group.seen is the average
    spawn_group INTEGER NOT NULL REFERENCES spawn_group ON DELETE CASCADE,
    seen_foe INTEGER NOT NULL REFERENCES seen_foe,
    level INTEGER NOT NULL,
    count INTEGER NOT NULL, -- of all visits together
    PRIMARY KEY (spawn_group, seen_foe, level)
) STRICT, WITHOUT ROWID;
CREATE INDEX spawn_kind_by_foe ON spawn_kind (seen_foe);

CREATE TABLE spawn (
    -- each foe of a group once, as they stood when they were first seen in one visit with the usual number of them
    id INTEGER PRIMARY KEY,
    spawn_group INTEGER NOT NULL REFERENCES spawn_group ON DELETE CASCADE,
    seen_foe INTEGER NOT NULL REFERENCES seen_foe,
    level INTEGER NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    plane INTEGER NOT NULL, -- the level of the ground
    looks INTEGER NOT NULL, -- degrees
    walking INTEGER NOT NULL DEFAULT 0, -- 1: it was walking when it was first seen
    appeared INTEGER NOT NULL DEFAULT 0 -- 1: it came into being while the player was near
) STRICT;
CREATE INDEX spawn_by_group ON spawn (spawn_group);
CREATE INDEX spawn_by_foe ON spawn (seen_foe);

CREATE TABLE spawn_point (
    -- where a group walks until a fight begins, so its patrol or a part of it: the longest way of one of its foes in all visits
    spawn_group INTEGER NOT NULL REFERENCES spawn_group ON DELETE CASCADE,
    place INTEGER NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    PRIMARY KEY (spawn_group, place)
) STRICT, WITHOUT ROWID;

CREATE VIEW foe_on_map AS
    -- all foes of a map, each once: what a map has to show
    SELECT map, location.name AS map_name, hard, number AS group_number, seen_foe, seen_foe.name, spawn.level, spawn.x, spawn.y,
           plane, looks, spawn_group.seen, visits
    FROM spawn
    JOIN spawn_group ON spawn_group.id = spawn_group
    JOIN map ON map.id = map
    LEFT JOIN location ON location.id = location
    JOIN seen_foe ON seen_foe.model = seen_foe;

-- NPCs

CREATE TABLE npc_visit (
    -- Recorded: one stay on a map on which an NPC was met. The same as in visit, but also in towns
    recording TEXT PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map
) STRICT, WITHOUT ROWID;
CREATE INDEX npc_visit_by_map ON npc_visit (map);

CREATE TABLE npc (
    -- Recorded: somebody who is no foe
    id INTEGER PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    name TEXT COLLATE NOCASE, -- in the language of the game. What it does is mostly in brackets, such as [Merchant]
    model INTEGER NOT NULL,
    level INTEGER NOT NULL,
    profession TEXT REFERENCES profession,
    secondary TEXT REFERENCES profession,
    x INTEGER NOT NULL, -- where it was first seen
    y INTEGER NOT NULL,
    plane INTEGER NOT NULL, -- the level of the ground
    looks INTEGER NOT NULL, -- degrees
    seen INTEGER NOT NULL, -- in so many visits
    shop TEXT CHECK (shop IN ('merchant', 'trader', 'collector', 'crafter', 'weaponsmith'))
) STRICT;
CREATE INDEX npc_by_map ON npc (map);
CREATE INDEX npc_by_name ON npc (name);
CREATE INDEX npc_by_model ON npc (model);

CREATE TABLE npc_page (
    -- a page of its dialog. It can depend on the quests of the character
    id INTEGER PRIMARY KEY,
    npc INTEGER NOT NULL REFERENCES npc ON DELETE CASCADE,
    place INTEGER NOT NULL,
    after INTEGER, -- the answer that leads here. Nothing: it comes first
    text TEXT,
    UNIQUE (npc, place)
) STRICT;

CREATE TABLE quest (
    id INTEGER PRIMARY KEY, -- of the game
    name TEXT COLLATE NOCASE
) STRICT;

CREATE TABLE npc_offer (
    -- what can be chosen on a page
    page INTEGER NOT NULL REFERENCES npc_page ON DELETE CASCADE,
    place INTEGER NOT NULL,
    dialog INTEGER NOT NULL, -- what a bot sends
    text TEXT,
    quest INTEGER REFERENCES quest,
    PRIMARY KEY (page, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX npc_offer_by_quest ON npc_offer (quest);

CREATE TABLE npc_ware (
    -- what it sells
    npc INTEGER NOT NULL REFERENCES npc ON DELETE CASCADE,
    place INTEGER NOT NULL,
    name TEXT COLLATE NOCASE,
    model INTEGER NOT NULL,
    kind INTEGER NOT NULL, -- as the game has it
    value INTEGER NOT NULL, -- what a merchant pays for one
    pieces INTEGER NOT NULL, -- so many are sold at once
    least_price INTEGER, -- gold that was asked for them. Nothing: not known, or it is no matter of gold alone
    most_price INTEGER,
    mods TEXT NOT NULL, -- damage, armor and upgrades, as the game has them
    PRIMARY KEY (npc, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX npc_ware_by_name ON npc_ware (name);

-- What is often asked for, put together

CREATE VIEW skill_number AS
    -- each number of each effect at each rank. rank is empty if the number never grows
    SELECT skill.id AS skill, skill.name AS skill_name, skill_effect.place, skill_effect.what, skill_effect.damage_type,
        skill_effect_number.name AS number, skill_scale_value.rank,
        coalesce(skill_effect_number.value, skill_scale_value.value) AS value
    FROM skill
    JOIN skill_effect ON skill_effect.skill = skill.id
    JOIN skill_effect_number ON skill_effect_number.effect = skill_effect.id
    LEFT JOIN skill_scale_value ON skill_scale_value.scale = skill_effect_number.scale;

CREATE VIEW area_foes AS
    -- the foes of each area by the wiki, with their levels
    SELECT location.name AS area, area.type, area_foe.name AS foe_name, foe.id AS foe, foe.profession, foe.creature,
        area_foe.boss, area_foe.only_if, area_foe_level.normal AS level, area_foe_level.hard AS hard_level
    FROM area
    JOIN location ON location.id = area.location
    JOIN area_foe ON area_foe.area = area.id
    JOIN foe ON foe.id = area_foe.foe
    LEFT JOIN area_foe_level ON area_foe_level.area_foe = area_foe.id;

CREATE VIEW seen_usual AS
    -- the most frequent value of each number of each recorded foe
    SELECT seen_foe.model, seen_foe.name, seen_stats.map, seen_stats.hard, seen_stats.level, seen_value.measure,
        seen_value.value, max(seen_value.count) AS count
    FROM seen_value
    JOIN seen_stats ON seen_stats.id = seen_value.stats
    JOIN seen_foe ON seen_foe.model = seen_stats.seen_foe
    GROUP BY seen_value.stats, seen_value.measure;

CREATE VIEW skill_against_foe AS
    -- skills that players can learn and that are strong against a foe because of its creature or a weakness
    SELECT foe.id AS foe, foe.name AS foe_name, skill.id AS skill, skill.name AS skill_name, skill.list,
        coalesce(skill_strong_against.weak_to, skill_strong_against.creature) AS because
    FROM skill_strong_against
    JOIN skill ON skill.id = skill_strong_against.skill AND skill.kind IS NULL
    JOIN foe ON foe.creature = skill_strong_against.creature
        OR foe.id IN (
            SELECT foe FROM foe_weakness
            WHERE foe_weakness.damage_type = skill_strong_against.weak_to AND NOT resists
        );

-- What the program itself needs, also in a new file

INSERT INTO profession (name, armor, foe_armor) VALUES
    ('warrior', 80, 20), ('paragon', 80, 20), ('ranger', 70, 10), ('assassin', 70, 10), ('dervish', 70, 10),
    ('monk', 60, 0), ('necromancer', 60, 0), ('mesmer', 60, 0), ('elementalist', 60, 0), ('ritualist', 60, 0);

INSERT INTO measure (name, meaning) VALUES
    ('max_health', 'points'),
    ('attack_time', 'seconds between two attacks, without anything that makes them faster'),
    ('attack_factor', 'what the attack time was multiplied with'),
    ('weapon', 'kind of the weapon, as the game has it'),
    ('speed', 'way per second in a fight, in steps of 10. Each look counts'),
    ('patrol_speed', 'way per second before it fights or is hurt'),
    ('noticed_at', 'distance to the nearest of the party when the first foe around began to fight without being hurt, in steps of 50'),
    ('attacks', 'how its attacks on anybody ended: hit, critical, failed (blocked or missed) or stopped'),
    ('damage', 'points that the player lost by a normal hit. They depend on the armor and the effects at that moment'),
    ('critical_damage', 'the same for critical hits');
