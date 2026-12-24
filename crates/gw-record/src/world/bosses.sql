-- The bosses of two lists, put together: gw1-database by build-wars, MIT, of 2019, and GWToolboxpp, MIT, of 2026
DROP TABLE boss_place;

CREATE TABLE boss (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE,
    name_de TEXT COLLATE NOCASE, -- as the German game shows it. Missing if only the newer list has the boss
    profession TEXT REFERENCES profession,
    foe INTEGER REFERENCES foe -- missing if no page of the wiki has this name
) STRICT;
CREATE INDEX boss_by_foe ON boss (foe);

CREATE TABLE boss_spawn (
    -- where a boss is, and when. The same boss can be on several maps
    id INTEGER PRIMARY KEY,
    boss INTEGER NOT NULL REFERENCES boss ON DELETE CASCADE,
    elite INTEGER REFERENCES skill, -- the skill that can be captured there
    map INTEGER, -- the number of the game, as in map_place of ground.db. Missing if only the older list has it
    location INTEGER REFERENCES location, -- the name of the map
    seldom INTEGER NOT NULL DEFAULT 0, -- 1: does not come each time, for example because several bosses share the place
    patrols INTEGER NOT NULL DEFAULT 0,
    hard_only INTEGER NOT NULL DEFAULT 0,
    level INTEGER -- of a dungeon
) STRICT;
CREATE INDEX boss_spawn_by_boss ON boss_spawn (boss);
CREATE INDEX boss_spawn_by_map ON boss_spawn (map);

CREATE TABLE boss_spawn_point (
    -- if there are several, it can be at any of them. None: the place is not known
    spawn INTEGER NOT NULL REFERENCES boss_spawn ON DELETE CASCADE,
    place INTEGER NOT NULL,
    continent TEXT NOT NULL,
    x INTEGER NOT NULL, -- of the map of the continent, not the X and Y of a bot: map_place in ground.db has the way to them
    y INTEGER NOT NULL,
    PRIMARY KEY (spawn, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE boss_spawn_when (
    -- it is only there under one of these conditions. None: always
    spawn INTEGER NOT NULL REFERENCES boss_spawn ON DELETE CASCADE,
    place INTEGER NOT NULL,
    relation TEXT NOT NULL CHECK (relation IN ('during', 'not during', 'before', 'after')),
    quest TEXT NOT NULL COLLATE NOCASE, -- or a mission
    PRIMARY KEY (spawn, place)
) STRICT, WITHOUT ROWID;
