CREATE TABLE landscape (
    -- all ground of the game, read from Gw.dat with `mcp ground`. Which map has which one is in map_place and mission_ground.
    -- For some of it, nobody knows the map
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
