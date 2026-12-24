CREATE TABLE landscape (
    -- the ground of a map, read from Gw.dat with `mcp ground`. Which map has which one is in map_place.
    -- ground and terrain are packed with zlib. All their numbers have the low byte first
    file INTEGER PRIMARY KEY, -- its number in Gw.dat
    west REAL NOT NULL, -- the edges, in the X and Y of a bot
    south REAL NOT NULL,
    east REAL NOT NULL,
    north REAL NOT NULL,
    -- Numbers of 4 bytes: how many pieces, links and exits, each by itself. Then lists, in which each number is the difference
    -- to the one before, and the first one to 0: plane, top, top_left, top_right, bottom, bottom_left and bottom_right of all
    -- pieces, as in ground_piece of world.db, then the first and the second piece of all links, then x and y of all exits
    ground BLOB NOT NULL,
    -- Heights, also of mountains and of what cannot be walked on. Points in rows from north to south, each from west to east,
    -- 192 units apart, and the first one in the north-western corner. More is higher
    columns INTEGER NOT NULL, -- points in a row
    terrain BLOB NOT NULL -- numbers of 2 bytes, each the difference to the one before in its row, and the first one to 0
) STRICT;

CREATE TABLE map_place (
    -- where a map is on the map of its continent. From GWToolboxpp, and the edges from the files of the game.
    -- x there is left + (x - west) / 96, and y is top + 1 + (north - y) / 96
    map INTEGER PRIMARY KEY, -- as in world.db
    name TEXT NOT NULL,
    landscape INTEGER NOT NULL REFERENCES landscape, -- several maps can share one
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
