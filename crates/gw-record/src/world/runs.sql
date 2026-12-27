-- What a vanquish gives: how long the recorded ones took, and what dropped

CREATE TABLE seen_run (
    -- Recorded: a stay on a map in hard mode in which foes died, by the counter of the vanquish. All of them together, or a part
    recording TEXT PRIMARY KEY, -- as in visit, so that none counts twice
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    party INTEGER NOT NULL, -- how many went there, with the player
    seconds INTEGER NOT NULL, -- until the last foe died
    dead_before INTEGER NOT NULL, -- foes that were dead when it began, because the bot was started again on the way
    killed INTEGER NOT NULL, -- in this stay
    still_left INTEGER NOT NULL, -- 0: vanquished
    coins INTEGER NOT NULL -- that lay on the ground
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_run_drop (
    -- items that lay on the ground. Nothing for a run with foes: older recordings do not have them
    recording TEXT NOT NULL REFERENCES seen_run ON DELETE CASCADE,
    rarity TEXT NOT NULL CHECK (rarity IN ('white', 'blue', 'purple', 'gold', 'green')),
    count INTEGER NOT NULL,
    PRIMARY KEY (recording, rarity)
) STRICT, WITHOUT ROWID;
