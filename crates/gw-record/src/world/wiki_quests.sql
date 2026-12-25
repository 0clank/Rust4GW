-- What the wiki says about quests. wiki_npc_quest has who gives them

CREATE TABLE wiki_quest (
    -- Wiki: each quest and mission once, by the name of its page, which is also the one in wiki_npc_quest
    name TEXT PRIMARY KEY COLLATE NOCASE,
    kind TEXT, -- Primary quest is a main quest, Secondary quest is not. A mission is a Mission
    campaign TEXT, -- several are joined with "and"
    is_repeatable INTEGER NOT NULL, -- 1: one can do it again
    is_alone INTEGER NOT NULL, -- 1: without a party
    is_master INTEGER NOT NULL, -- 1: the game calls it difficult
    source TEXT NOT NULL UNIQUE
) STRICT, WITHOUT ROWID;

CREATE TABLE wiki_quest_requirement (
    -- Wiki: what it takes to get the quest, besides the quests before it
    quest TEXT NOT NULL COLLATE NOCASE REFERENCES wiki_quest ON DELETE CASCADE,
    place INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('profession', 'character', 'level', 'hero', 'campaign', 'other')),
    needs TEXT NOT NULL, -- in words. A character is from Tyria, Cantha or Elona
    profession TEXT REFERENCES profession, -- if it is one. Of several, one is enough
    level INTEGER, -- if it is one: at least this
    PRIMARY KEY (quest, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_quest_requirement_by_profession ON wiki_quest_requirement (profession);

CREATE TABLE wiki_quest_next (
    -- Wiki: what comes after a quest or mission. A few of the names are in no other table
    quest TEXT NOT NULL COLLATE NOCASE,
    next TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (quest, next)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_quest_next_by_next ON wiki_quest_next (next);

CREATE TABLE wiki_quest_step (
    -- Wiki: what one has to do
    quest TEXT NOT NULL COLLATE NOCASE REFERENCES wiki_quest ON DELETE CASCADE,
    place INTEGER NOT NULL,
    step TEXT NOT NULL,
    PRIMARY KEY (quest, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE wiki_quest_reward (
    -- Wiki: what one gets for it
    quest TEXT NOT NULL COLLATE NOCASE REFERENCES wiki_quest ON DELETE CASCADE,
    place INTEGER NOT NULL,
    reward TEXT NOT NULL,
    amount INTEGER NOT NULL,
    only_if TEXT, -- who gets it or what one can choose, if not everybody gets it
    PRIMARY KEY (quest, place)
) STRICT, WITHOUT ROWID;

CREATE TABLE wiki_main_quest (
    -- Wiki: the main quests and missions of a campaign, in their order. Those of a class are the ones with its profession and with none
    campaign TEXT NOT NULL REFERENCES campaign,
    place INTEGER NOT NULL,
    chapter TEXT NOT NULL,
    quest TEXT NOT NULL COLLATE NOCASE REFERENCES wiki_quest,
    profession TEXT REFERENCES profession, -- only for this class
    is_native INTEGER, -- 1: only for characters who began in this campaign, 0: only for all others
    only_if TEXT, -- when it is part of the way, if not always
    PRIMARY KEY (campaign, place)
) STRICT, WITHOUT ROWID;
CREATE INDEX wiki_main_quest_by_quest ON wiki_main_quest (quest);
