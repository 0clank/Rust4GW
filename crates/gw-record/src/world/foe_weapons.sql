-- How strong the weapons of foes are

CREATE TABLE foe_weapon (
    -- Recorded in hard mode: percent of the damage of the usual weapon of its type. The wiki has no numbers for weapons of foes.
    -- Only kinds whose weapon is not in seen_item, with 15 hits or more that clearly differ
    seen_foe INTEGER NOT NULL, -- its number in the game
    level INTEGER NOT NULL,
    percent INTEGER NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (seen_foe, level)
) STRICT, WITHOUT ROWID;

INSERT INTO foe_weapon (seen_foe, level, percent, why) VALUES
    (4005, 25, 140, '13 critical hits on spirits did 1.47 times what claws that nobody has looked at do, and 4 others 1.34 times');
