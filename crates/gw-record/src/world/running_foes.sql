-- Foes that a visit only showed when they came running, fought already or were hurt. Where they stand in peace is not known, but
-- without them a map has too few foes. Those in spawn are not in here

CREATE TABLE running_foe (
    -- Recorded: each of them once
    id INTEGER PRIMARY KEY,
    visit INTEGER NOT NULL REFERENCES visit ON DELETE CASCADE,
    seen_foe INTEGER NOT NULL REFERENCES seen_foe,
    level INTEGER NOT NULL,
    x INTEGER NOT NULL, -- where it was first seen, so not its usual place
    y INTEGER NOT NULL,
    plane INTEGER NOT NULL -- the level of the ground
) STRICT;
CREATE INDEX running_foe_by_visit ON running_foe (visit);
