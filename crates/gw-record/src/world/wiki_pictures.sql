-- The names of the pictures on the pages of the wiki. The pictures belong to the game, so they are not here: whoever shows one loads it from
-- the wiki. An item has its own name with .png there

CREATE TABLE wiki_picture (
    -- Wiki: the picture of a foe, an animal or an NPC. Many share one with others who look the same
    source TEXT PRIMARY KEY, -- the page, as in foe, animal and wiki_npc
    file TEXT NOT NULL -- such as `Am Fah Ranger.jpg`
) STRICT, WITHOUT ROWID;
