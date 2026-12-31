-- Where on a map the party fought and died, and where loot lay: for the heatmaps of the website

CREATE TABLE seen_stay (
    -- Recorded: a stay on a map in which the party fought, died or found something. Also of recordings that are in no visit
    recording TEXT PRIMARY KEY, -- as in visit, so that none counts twice
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    hard INTEGER NOT NULL,
    party INTEGER NOT NULL -- how many went there, with the player
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_spot (
    recording TEXT NOT NULL REFERENCES seen_stay ON DELETE CASCADE,
    -- 'death': somebody of the party died there. 'fight': the player was there during a fight, in squares of 250 by their middle. A
    -- fight ends when nobody was hit for 8 s. 'coins' and the rarities: something lay there. Older recordings have no fights or no loot
    what TEXT NOT NULL CHECK (what IN ('death', 'fight', 'coins', 'white', 'blue', 'purple', 'gold', 'green')),
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    amount INTEGER NOT NULL, -- how many. Of a fight: milliseconds
    PRIMARY KEY (recording, what, x, y)
) STRICT, WITHOUT ROWID;
