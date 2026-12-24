-- Which foe of the wiki a kind probably is, until a recording has its name from the game

ALTER TABLE seen_foe ADD COLUMN is_guess INTEGER NOT NULL DEFAULT 1; -- 0: the name is from the game. 1: worked out from the wiki

CREATE TABLE foe_guess (
    -- by hand, where more than map, profession and level is needed. A name from the game counts more
    model INTEGER PRIMARY KEY, -- its number in the game
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    why TEXT NOT NULL
) STRICT;
CREATE INDEX foe_guess_by_foe ON foe_guess (foe);
