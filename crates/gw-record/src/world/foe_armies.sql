-- Whom foes belong to, as bosses have names that do not tell it. And more foes that fight each other

CREATE TABLE foe_army (
    -- Wiki: the affiliations of a kind of foe, such as Outcasts. The wildlife of a region is one of them too, but fights within itself
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    army TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (foe, army)
) STRICT, WITHOUT ROWID;

-- 1: only foes with exactly these names, and it says nothing about other maps
ALTER TABLE foe_rival ADD COLUMN exactly INTEGER NOT NULL DEFAULT 0;

-- The constructs and Shiro'ken stand among the Afflicted in Sunjiang District and never fought them
UPDATE foe_rival SET one = 'Shiro''s army' WHERE one = 'Afflicted';

INSERT INTO foe_rival (location, one, other, source)
    SELECT id, 'Naga', 'Outcast', 'https://wiki.guildwars.com/wiki/Boreas_Seabed_(explorable_area)'
    FROM location WHERE name = 'Boreas Seabed';
INSERT INTO foe_rival (location, one, other, source)
    SELECT id, 'Outcast', 'Kraken Spawn', 'recorded' FROM location WHERE name = 'Boreas Seabed';
INSERT INTO foe_rival (location, one, other, source)
    SELECT id, 'Naga', column1, 'recorded' FROM location JOIN (VALUES ('Rot Wallow'), ('Island Guardian'), ('Seacrash'))
    WHERE name = 'Maishang Hills';
INSERT INTO foe_rival (location, one, other, source)
    SELECT id, 'Insect', NULL, 'recorded' FROM location WHERE name = 'Drazach Thicket';
INSERT INTO foe_rival (location, one, other, exactly, source)
    SELECT id, column1, 'Mantid Monitor', 1, 'https://wiki.guildwars.com/wiki/Sunqua_Vale'
    FROM location JOIN (VALUES ('Mantid Drone Hatchling'), ('Mantid Monitor Hatchling')) WHERE name = 'Sunqua Vale';

INSERT INTO note (about, text) VALUES
    ('foe_army', 'The field Affiliation of each page of the wiki'),
    ('foe_rival', 'Recorded pairs: foes of both kinds were within 700 of each other for 4 seconds and more, and nearly all of them fought. In Maishang Hills 13 of 15 Naga beside Rot Wallows, in Drazach Thicket 65 mantises beside other foes');
