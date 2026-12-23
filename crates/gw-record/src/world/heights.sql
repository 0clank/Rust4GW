
CREATE TABLE ground_height (
    -- Recorded: how high the ground of a piece is, at points in rows with the same distances
    map INTEGER NOT NULL,
    piece INTEGER NOT NULL,
    columns INTEGER NOT NULL, -- points in a row, from the left wall to the right one
    heights TEXT NOT NULL CHECK (json_valid(heights)), -- a list, row by row from the upper side to the lower one. More is higher, null is unknown
    PRIMARY KEY (map, piece),
    FOREIGN KEY (map, piece) REFERENCES ground_piece ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
