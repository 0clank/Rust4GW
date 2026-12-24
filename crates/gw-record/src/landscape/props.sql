CREATE TABLE props (
    -- what blocks the view on a map, such as walls and rocks, read from Gw.dat with `mcp props`. One row for each box. They are
    -- simple boxes, not the shapes of the game. Position and scale are in the units of X and Y of a bot
    landscape INTEGER NOT NULL, -- as in ground.db, where map_place says which map has which one
    box INTEGER NOT NULL, -- counts from 1 on each landscape
    position_x INTEGER NOT NULL, -- the middle of the box, rounded to 10
    position_y INTEGER NOT NULL,
    position_height INTEGER NOT NULL, -- more is higher
    scale_length INTEGER NOT NULL, -- the whole size from end to end, rounded to 20
    scale_width INTEGER NOT NULL,
    scale_height INTEGER NOT NULL,
    -- In whole degrees. Without any, the length goes along x and the width along y. First it is rolled, then pitched, then yawed
    rotation_yaw INTEGER NOT NULL, -- around the height, from x to y
    rotation_pitch INTEGER NOT NULL, -- the end of the length goes down
    rotation_roll INTEGER NOT NULL, -- around its length: the end of the width goes up
    PRIMARY KEY (landscape, box)
) STRICT, WITHOUT ROWID;
