-- Those who fight for the party: what the wiki says that they use, and who goes along. The contents are made from its pages

CREATE TABLE wiki_npc_skill (
    -- Wiki: the skills it uses. Most have one list, others a list for each map, quest or side
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    place INTEGER NOT NULL,
    heading TEXT NOT NULL COLLATE NOCASE, -- of the list, such as "Ally / During Zen Daijun mission". Empty if it has none
    skill TEXT NOT NULL COLLATE NOCASE, -- as in table skill
    only_if TEXT, -- such as "Not on Shing Jea Island"
    PRIMARY KEY (npc, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE wiki_npc_rank (
    -- Wiki: ranks of its attributes, for the list with the same heading
    npc INTEGER NOT NULL REFERENCES wiki_npc ON DELETE CASCADE,
    heading TEXT NOT NULL COLLATE NOCASE,
    attribute TEXT NOT NULL COLLATE NOCASE,
    only_if TEXT NOT NULL, -- such as "in hard mode". Empty if always
    least INTEGER NOT NULL,
    most INTEGER NOT NULL,
    PRIMARY KEY (npc, heading, attribute, only_if)
) STRICT, WITHOUT ROWID;

CREATE TABLE ally_must_live (
    -- Wiki: the mission or quest fails when one of them dies
    location INTEGER NOT NULL REFERENCES location,
    name TEXT NOT NULL COLLATE NOCASE, -- as in table wiki_npc
    PRIMARY KEY (location, name)
) STRICT, WITHOUT ROWID;

-- Recorded: it has walked along with the player, in at least one visit
ALTER TABLE npc ADD COLUMN goes_along INTEGER NOT NULL DEFAULT 0;
