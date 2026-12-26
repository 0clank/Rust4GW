-- How fast groups go on their patrol. Most walk, and some always run, such as the Outcasts in Rhea's Crater

CREATE TABLE spawn_speed (
    -- Recorded: in how many looks a foe of the group went so fast before a fight began, all visits together
    spawn_group INTEGER NOT NULL REFERENCES spawn_group ON DELETE CASCADE,
    speed INTEGER NOT NULL, -- in tens. In hard mode foes are faster by a third
    count INTEGER NOT NULL,
    PRIMARY KEY (spawn_group, speed)
) STRICT, WITHOUT ROWID;

ALTER TABLE spawn_group ADD COLUMN watched INTEGER NOT NULL DEFAULT 0; -- for so many seconds at most somebody saw one of them in peace. Without a speed it stood all the time
