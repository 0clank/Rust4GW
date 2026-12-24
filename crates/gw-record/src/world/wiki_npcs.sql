-- What the wiki says about NPCs. Table npc has those that were recorded, and where they stand. The view npc_of_wiki joins both

CREATE TABLE wiki_npc (
    -- Wiki: somebody who is no foe, each page once, no matter on how many maps
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL COLLATE NOCASE, -- without what it does in brackets
    profession TEXT REFERENCES profession, -- the first, if there are several
    creature TEXT, -- such as Human
    source TEXT NOT NULL UNIQUE
) STRICT;
CREATE INDEX wiki_npc_by_name ON wiki_npc (name);

CREATE TABLE wiki_npc_service (
    -- Wiki: what it does, such as merchant, collector or rune trader
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    service TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (npc, service)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_npc_service_by_name ON wiki_npc_service (service);

CREATE TABLE wiki_npc_location (
    -- Wiki: the maps it is on. Where it stands there is only known from recordings
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    location INTEGER NOT NULL REFERENCES location,
    only_if TEXT, -- when it is there, if not always
    PRIMARY KEY (npc, location)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_npc_by_location ON wiki_npc_location (location);

CREATE TABLE wiki_npc_ware (
    -- Wiki: what one can get from it. Traders have no price, because theirs changes all the time
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    place INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('sells', 'collector', 'crafts', 'armor', 'skill')),
    name TEXT NOT NULL COLLATE NOCASE,
    details TEXT, -- damage, energy, what it needs and its bonuses
    gold INTEGER, -- fixed price. What else it wants is in wiki_npc_ware_cost
    PRIMARY KEY (npc, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_npc_ware_by_name ON wiki_npc_ware (name);

CREATE TABLE wiki_npc_ware_cost (
    -- Wiki: items and materials that a collector or crafter wants for a ware
    npc INTEGER NOT NULL,
    place INTEGER NOT NULL,
    item TEXT NOT NULL COLLATE NOCASE,
    amount INTEGER NOT NULL,
    PRIMARY KEY (npc, place, item),
    FOREIGN KEY (npc, place) REFERENCES wiki_npc_ware ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_npc_ware_cost_by_item ON wiki_npc_ware_cost (item);

CREATE TABLE wiki_npc_quest (
    -- Wiki: quests that it has something to do with. quest has the numbers of the game, by the same name
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    quest TEXT NOT NULL COLLATE NOCASE,
    gives INTEGER NOT NULL, -- 1: one gets the quest from it, as far as the page says so
    PRIMARY KEY (npc, quest)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_npc_quest_by_name ON wiki_npc_quest (quest);

CREATE VIEW location_key AS
    -- the game writes "Ascalon City Default" and "Droknars Forge", the wiki "Ascalon City" and "Droknar's Forge": the same key for both.
    -- An outpost and its mission have the same name in the game
    SELECT id AS location,
        lower(replace(replace(replace(replace(replace(replace(replace(name, ' Default', ''), ' (outpost)', ''), '''', ''), ',', ''), '(', ''), ')', ''),
            ' explorable area', ' explorable')) AS key
    FROM location;

CREATE VIEW npc_of_wiki AS
    -- each recorded NPC with the one of the wiki that has its name and is on its map. Several of the same name share one
    SELECT npc.id AS npc, wiki_npc.id AS wiki_npc
    FROM npc
    JOIN map ON map.id = npc.map
    JOIN location_key AS here ON here.location = map.location
    JOIN wiki_npc ON wiki_npc.name = trim(CASE instr(npc.name, '[') WHEN 0 THEN npc.name ELSE substr(npc.name, 1, instr(npc.name, '[') - 1) END)
    WHERE EXISTS (
        SELECT 1 FROM wiki_npc_location
        JOIN location_key AS there ON there.location = wiki_npc_location.location
        WHERE wiki_npc_location.npc = wiki_npc.id AND there.key = here.key
    );
