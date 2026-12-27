-- What the wiki says about items: which foes drop them. Who sells or makes them and who collects them is in wiki_npc_ware and
-- wiki_npc_ware_cost, by the same names

CREATE TABLE wiki_item (
    -- Wiki: each item that a foe drops, or that an NPC sells, makes, gives or wants
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    kind TEXT CHECK (kind IN ('unique', 'material', 'rare material')), -- nothing: any other
    model INTEGER, -- the number of the kind in the game, if it is known. Several can have the same
    source TEXT NOT NULL -- its page. Some have none yet
) STRICT;
CREATE INDEX wiki_item_by_model ON wiki_item (model);

CREATE TABLE wiki_drop (
    -- Wiki: what a kind of foe drops besides gold, runes and usual weapons. How often is not known
    foe INTEGER NOT NULL REFERENCES foe ON DELETE CASCADE,
    item INTEGER NOT NULL REFERENCES wiki_item ON DELETE CASCADE,
    only_if TEXT, -- where or when it does, if not always
    note TEXT, -- what else the page says, such as how many, or that somebody still has to check it
    PRIMARY KEY (foe, item)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_drop_by_item ON wiki_drop (item);

-- To look for one, and nothing depends on it
ALTER TABLE animal ADD COLUMN family TEXT; -- such as cat or bird
