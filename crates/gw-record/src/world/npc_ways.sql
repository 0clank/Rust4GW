-- Recorded: where an NPC such as a guard walks back and forth

CREATE TABLE npc_way (
    -- from its first point on, as long as it was watched without a break: the patrol or a part of it
    npc INTEGER NOT NULL REFERENCES npc ON DELETE CASCADE,
    place INTEGER NOT NULL,
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    PRIMARY KEY (npc, place)
) STRICT, WITHOUT ROWID;

-- Way per second on it. NULL if nobody has seen it walk
ALTER TABLE npc ADD COLUMN patrol_speed INTEGER;
