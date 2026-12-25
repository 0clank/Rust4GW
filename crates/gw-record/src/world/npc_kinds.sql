-- What kind of NPC somebody is, and which quests one gets there. The map viewer draws both

CREATE TABLE npc_kind (
    -- By hand: the kinds of NPCs. Who does several things is of the first of them, by place
    name TEXT PRIMARY KEY,
    place INTEGER NOT NULL UNIQUE
) STRICT, WITHOUT ROWID;
INSERT INTO npc_kind VALUES
    ('storage', 1), ('merchant', 2), ('materials', 3), ('runes', 4), ('dyes', 5), ('scrolls', 6), ('weapons', 7), ('armor', 8), ('crafters', 9),
    ('collector', 10), ('skills', 11), ('travel', 12), ('guild', 13), ('pets', 14), ('clothes', 15), ('henchmen', 16), ('guard', 17), ('others', 18);

CREATE TABLE npc_kind_word (
    -- By hand: which words mean which kind: the services of the wiki, npc.shop, and what stands in brackets in the names of the game
    word TEXT PRIMARY KEY COLLATE NOCASE,
    kind TEXT NOT NULL REFERENCES npc_kind
) STRICT, WITHOUT ROWID;
INSERT INTO npc_kind_word VALUES
    ('vault box', 'storage'), ('storage', 'storage'),
    ('merchant', 'merchant'),
    ('material trader', 'materials'), ('rare material trader', 'materials'), ('materials', 'materials'),
    ('rune trader', 'runes'), ('dye trader', 'dyes'), ('rare scroll trader', 'scrolls'), ('scroll trader', 'scrolls'),
    ('weaponsmith', 'weapons'), ('weapons', 'weapons'),
    ('armorer', 'armor'), ('hero armorer', 'armor'), ('armor', 'armor'),
    ('artisan', 'crafters'), ('crafter', 'crafters'), ('consumable crafter', 'crafters'),
    ('collector', 'collector'),
    ('skill trainer', 'skills'), ('hero skill trainer', 'skills'), ('skills', 'skills'), ('profession trainer', 'skills'),
    ('profession changer', 'skills'), ('hero tutorial', 'skills'),
    ('gatekeeper', 'travel'), ('mission briefing', 'travel'), ('mission starter', 'travel'), ('travel npc', 'travel'), ('arena guard', 'travel'),
    ('guild registrar', 'guild'), ('guild emblemer', 'guild'), ('guild hall services', 'guild'), ('alliance service', 'guild'),
    ('allegiance', 'guild'), ('faction reward', 'guild'),
    ('pet tamer', 'pets'),
    ('costume maker', 'clothes'), ('festival hat maker', 'clothes'), ('festival hats', 'clothes'), ('stylist', 'clothes'),
    ('henchman', 'henchmen'), ('hero', 'henchmen');

CREATE VIEW wiki_npc_is AS
    -- the kind of each NPC of the wiki
    SELECT wiki_npc.id AS wiki_npc,
        coalesce(
            (SELECT npc_kind.name FROM wiki_npc_service
             JOIN npc_kind_word ON npc_kind_word.word = wiki_npc_service.service
             JOIN npc_kind ON npc_kind.name = npc_kind_word.kind
             WHERE wiki_npc_service.npc = wiki_npc.id ORDER BY npc_kind.place LIMIT 1),
            CASE WHEN ' ' || wiki_npc.name || ' ' LIKE '% guard %' OR ' ' || wiki_npc.name LIKE '% guardsman %' THEN 'guard' ELSE 'others' END
        ) AS kind
    FROM wiki_npc;

CREATE VIEW npc_is AS
    -- the kind of each recorded NPC, by what the wiki says, by its shop and by its name
    SELECT npc.id AS npc,
        coalesce(
            (SELECT npc_kind.name FROM (
                 SELECT wiki_npc_service.service AS word FROM npc_of_wiki
                 JOIN wiki_npc_service ON wiki_npc_service.npc = npc_of_wiki.wiki_npc WHERE npc_of_wiki.npc = npc.id
                 UNION SELECT npc.shop
                 UNION SELECT rtrim(substr(npc.name, instr(npc.name, '[') + 1), ']') WHERE instr(npc.name, '[') > 0) AS said
             JOIN npc_kind_word ON npc_kind_word.word = said.word
             JOIN npc_kind ON npc_kind.name = npc_kind_word.kind
             ORDER BY npc_kind.place LIMIT 1),
            CASE WHEN ' ' || npc.name || ' ' LIKE '% guard %' OR ' ' || npc.name LIKE '% guardsman %' THEN 'guard' ELSE 'others' END
        ) AS kind
    FROM npc;

CREATE VIEW wiki_quest_class AS
    -- the classes that a quest is for. A quest that has none here is for all, and so is one for all six classes of Prophecies
    SELECT DISTINCT quest, profession FROM wiki_quest_requirement AS one
    WHERE profession IS NOT NULL
        AND (SELECT count(DISTINCT profession) FROM wiki_quest_requirement AS every WHERE every.quest = one.quest) < 6;

CREATE VIEW npc_quest AS
    -- the quests of each recorded NPC. A quest can be a main quest and one of a class at once
    SELECT npc_of_wiki.npc, wiki_npc_quest.quest,
        wiki_npc_quest.gives, -- 1: it starts there, 0: it goes on or ends there
        wiki_quest.kind = 'Primary quest' AS is_main,
        (SELECT group_concat(profession, ', ') FROM wiki_quest_class WHERE wiki_quest_class.quest = wiki_npc_quest.quest) AS classes -- NULL: for all
    FROM npc_of_wiki
    JOIN wiki_npc_quest ON wiki_npc_quest.npc = npc_of_wiki.wiki_npc
    LEFT JOIN wiki_quest ON wiki_quest.name = wiki_npc_quest.quest
    WHERE wiki_quest.kind IS NOT 'Mission';
