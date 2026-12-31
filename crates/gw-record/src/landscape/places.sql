CREATE TABLE map_place (
    -- where a map is on the map of its continent, or nothing about that for dungeons. From GWToolboxpp, and the edges from the files of the game.
    -- x there is left + (x - west) / 96, and y is top + 1 + (north - y) / 96
    map INTEGER PRIMARY KEY, -- as in world.db
    name TEXT NOT NULL,
    landscape INTEGER NOT NULL REFERENCES landscape, -- several maps can share one
    continent INTEGER, -- as the game counts them: 0 Tyria, 1 of the developers, 2 Cantha, 3 Battle Isles, 4 Elona, 5 Realm of Torment
    left INTEGER, -- in units of the map of the continent, where y grows to the south
    top INTEGER,
    right INTEGER,
    bottom INTEGER,
    west REAL NOT NULL, -- the edges in the X and Y of a bot
    south REAL NOT NULL,
    east REAL NOT NULL,
    north REAL NOT NULL
) STRICT;

CREATE TABLE mission_ground (
    -- the missions that are played on another ground than that of their outpost. Both have the same number, so map_place only has
    -- the ground of the outpost
    map INTEGER PRIMARY KEY, -- as in map_place
    name TEXT NOT NULL,
    landscape INTEGER NOT NULL REFERENCES landscape
) STRICT;
