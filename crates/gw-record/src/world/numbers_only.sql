-- Visits that say nothing about places, such as a second one of a map whose groups roam: they would all be taken for new groups

CREATE TABLE numbers_only (
    -- By hand: only the numbers and skills of the foes and of the party count, not where foes, NPCs and animals were
    recording TEXT PRIMARY KEY, -- as in visit
    reason TEXT NOT NULL
) STRICT, WITHOUT ROWID;
