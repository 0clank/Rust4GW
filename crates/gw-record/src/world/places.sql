
CREATE TABLE map_place (
    -- where a map is on the map of its continent. From GWToolboxpp, and the edges from the files of the game.
    -- x there is left + (x - west) / 96, and y is top + 1 + (north - y) / 96
    map INTEGER PRIMARY KEY REFERENCES map ON DELETE CASCADE,
    landscape INTEGER NOT NULL, -- the file of the game with its ground, in world/ground.db. Several maps can share one
    continent INTEGER NOT NULL, -- as the game counts them: 0 Tyria, 1 of the developers, 2 Cantha, 3 Battle Isles, 4 Elona, 5 Realm of Torment
    left INTEGER NOT NULL, -- in units of the map of the continent, where y grows to the south
    top INTEGER NOT NULL,
    right INTEGER NOT NULL,
    bottom INTEGER NOT NULL,
    west REAL NOT NULL, -- the edges in the X and Y of a bot
    south REAL NOT NULL,
    east REAL NOT NULL,
    north REAL NOT NULL
) STRICT;
CREATE INDEX map_place_by_landscape ON map_place (landscape);
