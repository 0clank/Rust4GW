-- What recorded foes hold and wear, item by item

CREATE TABLE seen_item (
    -- Recorded: an item that a foe had. The same one only once
    id INTEGER PRIMARY KEY,
    model INTEGER NOT NULL, -- its number in the game
    item_type INTEGER NOT NULL, -- as the game has it
    kind TEXT, -- as in weapon, or armor. Nothing for other types
    least_damage INTEGER,
    most_damage INTEGER,
    armor INTEGER, -- of a shield
    requirement INTEGER NOT NULL, -- the rank that it needs
    attribute TEXT, -- as in attribute, of which this is the rank
    mods TEXT NOT NULL, -- damage, armor and upgrades: 4 bytes each, as the game has them
    UNIQUE (model, item_type, mods)
) STRICT;

CREATE TABLE seen_item_upgrade (
    item INTEGER NOT NULL REFERENCES seen_item ON DELETE CASCADE,
    mod TEXT NOT NULL, -- as in upgrade
    PRIMARY KEY (item, mod)
) STRICT, WITHOUT ROWID;

CREATE TABLE seen_holding (
    -- Recorded: how many foes had just the same items. Recorders look at up to six of a kind on a map. A row without items: the
    -- game showed none, which is only written for the first one of a kind on a map
    id INTEGER PRIMARY KEY,
    stats INTEGER NOT NULL REFERENCES seen_stats ON DELETE CASCADE,
    count INTEGER NOT NULL
) STRICT;
CREATE INDEX seen_holding_by_stats ON seen_holding (stats);

CREATE TABLE seen_holding_item (
    holding INTEGER NOT NULL REFERENCES seen_holding ON DELETE CASCADE,
    place INTEGER NOT NULL,
    item INTEGER NOT NULL REFERENCES seen_item,
    PRIMARY KEY (holding, place)
) STRICT, WITHOUT ROWID;

CREATE VIEW foe_item AS
    -- One row for each item that foes of a kind had, on all maps together
    SELECT seen_foe.model, seen_foe.name, seen_foe.profession, seen_stats.hard, seen_stats.level,
        sum(seen_holding.count) AS times,
        (SELECT sum(h.count) FROM seen_holding h JOIN seen_stats s ON s.id = h.stats
            WHERE s.seen_foe = seen_foe.model AND s.hard = seen_stats.hard AND s.level = seen_stats.level) AS looked_at,
        seen_item.kind, seen_item.least_damage, seen_item.most_damage, seen_item.armor,
        seen_item.requirement, seen_item.attribute,
        (SELECT group_concat(mod, ', ') FROM seen_item_upgrade WHERE item = seen_item.id) AS upgrades,
        seen_item.model AS item_model, seen_item.id AS item
    FROM seen_holding
    JOIN seen_stats ON seen_stats.id = seen_holding.stats
    JOIN seen_foe ON seen_foe.model = seen_stats.seen_foe
    JOIN seen_holding_item ON seen_holding_item.holding = seen_holding.id
    JOIN seen_item ON seen_item.id = seen_holding_item.item
    GROUP BY seen_foe.model, seen_stats.hard, seen_stats.level, seen_item.id;
