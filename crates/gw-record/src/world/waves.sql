-- Some foes come only when others of their group are dead, as the mantids in the tunnels of Sunqua Vale

ALTER TABLE spawn ADD COLUMN wave INTEGER NOT NULL DEFAULT 0; -- it comes when all of its group with a lower number are dead. 0: it waits for nobody

DROP VIEW late_foe;
CREATE VIEW late_foe AS
    -- foes that only appeared when the player was near, and where the player stood then. With a wave above 0, others had to die before
    SELECT map, hard, number AS group_number, seen_foe, name, spawn.level, spawn.x, spawn.y, plane, player_x, player_y, wave
    FROM spawn
    JOIN spawn_group ON spawn_group.id = spawn_group
    JOIN seen_foe ON seen_foe.model = seen_foe
    WHERE appeared = 1;
