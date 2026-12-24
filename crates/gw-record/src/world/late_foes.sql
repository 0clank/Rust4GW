-- Some foes only come into being when the player gets near. A bot has to go there, or it never meets them

ALTER TABLE spawn ADD COLUMN player_x INTEGER; -- where the player stood when it appeared. Missing if it did not, or if nobody knows
ALTER TABLE spawn ADD COLUMN player_y INTEGER;

CREATE VIEW late_foe AS
    -- foes that only appeared when the player was near, and where the player stood then
    SELECT map, hard, number AS group_number, seen_foe, name, spawn.level, spawn.x, spawn.y, plane, player_x, player_y
    FROM spawn
    JOIN spawn_group ON spawn_group.id = spawn_group
    JOIN seen_foe ON seen_foe.model = seen_foe
    WHERE appeared = 1;
