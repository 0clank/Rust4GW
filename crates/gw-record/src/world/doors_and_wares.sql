CREATE TABLE door (
    -- Recorded: a level of the ground that the game had closed at some time, such as a door. It can be open at another time
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    plane INTEGER NOT NULL, -- as in ground_piece
    PRIMARY KEY (map, plane)
) STRICT, WITHOUT ROWID;

-- How the mods of an item show that it has this upgrade: digits that are in npc_ware.mods. From the original
ALTER TABLE upgrade ADD COLUMN digits TEXT;

CREATE TABLE dye (
    -- the colors of a vial of dye
    id INTEGER PRIMARY KEY, -- as the game has it
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
) STRICT;
INSERT INTO dye VALUES (2, 'Blue'), (3, 'Green'), (4, 'Purple'), (5, 'Red'), (6, 'Yellow'), (7, 'Brown'), (8, 'Orange'), (9, 'Silver'),
    (10, 'Black'), (11, 'Gray'), (12, 'White'), (13, 'Pink');

CREATE VIEW ware_exactly AS
    -- which rune, insignia or color a ware is: the game calls all runes of a profession the same, and all dyes too
    SELECT npc_ware.npc, npc_ware.place, upgrade.name AS exactly
    FROM npc_ware JOIN upgrade ON npc_ware.kind = 8 AND upgrade.kind IN ('runes', 'insignias') AND instr(npc_ware.mods, upgrade.digits) > 0
    UNION ALL
    SELECT npc_ware.npc, npc_ware.place, dye.name
    FROM npc_ware JOIN dye ON npc_ware.kind = 10 AND substr(npc_ware.mods, 3, 2) = printf('%02X', dye.id);
