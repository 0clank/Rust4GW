-- Whom foes attack besides the party

CREATE TABLE npc_prey (
    -- Recorded: people of a map who do not fight, and whom foes attack all the same
    location INTEGER NOT NULL REFERENCES location,
    name TEXT NOT NULL COLLATE NOCASE,
    why TEXT NOT NULL,
    PRIMARY KEY (location, name)
) STRICT, WITHOUT ROWID;

INSERT INTO npc_prey (location, name, why)
    SELECT id, 'Canthan Peasant', 'Am Fah and Jade Brotherhood attacked 19 of 89 and killed 16' FROM location WHERE name = 'Wajjun Bazaar';
INSERT INTO foe_rival (location, one, other, hard_only, source)
    SELECT id, 'Afflicted', 'Am Fah', 0, 'recorded' FROM location WHERE name IN ('Sunjiang District', 'Pongmei Valley');
