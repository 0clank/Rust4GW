-- Animals that a ranger can tame. They are no foes until somebody attacks them, but they count for a vanquish

CREATE TABLE animal (
    -- Wiki: the kinds that can be tamed
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    source TEXT NOT NULL
) STRICT;

CREATE TABLE area_animal (
    -- Wiki: which of them an area has. Where they stand is only known from recordings
    area INTEGER NOT NULL REFERENCES area ON DELETE CASCADE,
    animal INTEGER NOT NULL REFERENCES animal,
    level INTEGER NOT NULL,
    PRIMARY KEY (area, animal, level)
) STRICT, WITHOUT ROWID;
CREATE INDEX area_animal_by_animal ON area_animal (animal);

CREATE TABLE animal_visit (
    -- a stay that is in seen_animal: none counts twice
    recording TEXT PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_animal (
    -- Recorded: each animal of a map once, also those that nobody can tame. Pets of the party are not in here
    id INTEGER PRIMARY KEY,
    map INTEGER NOT NULL REFERENCES map ON DELETE CASCADE,
    name TEXT COLLATE NOCASE, -- in the language of the game
    model INTEGER NOT NULL,
    level INTEGER NOT NULL,
    x INTEGER NOT NULL, -- where it was first seen. It walks around
    y INTEGER NOT NULL,
    plane INTEGER NOT NULL, -- the level of the ground
    seen INTEGER NOT NULL -- in so many visits
) STRICT;
CREATE INDEX seen_animal_by_map ON seen_animal (map);
CREATE INDEX seen_animal_by_model ON seen_animal (model);

CREATE VIEW animal_on_map AS
    -- all animals of a map with their names, and which kind that can be tamed they are: missing if none, or if nobody has read the name
    SELECT seen_animal.id, map, named.name, animal.name AS tameable, model, level, x, y, plane, seen,
           (SELECT count(*) FROM animal_visit WHERE animal_visit.map = seen_animal.map) AS visits
    FROM seen_animal
    LEFT JOIN (SELECT model AS of_model, min(name) AS name FROM seen_animal WHERE name IS NOT NULL GROUP BY model) AS named
        ON of_model = model
    LEFT JOIN animal ON named.name IN (animal.name, 'Elder ' || animal.name);
