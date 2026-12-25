-- From how far foes attack

CREATE TABLE foe_reach (
    -- Recorded: foes that attack from less far than what they hold should reach. Only kinds with 13 attacks or more
    seen_foe INTEGER PRIMARY KEY, -- its number in the game
    reach INTEGER NOT NULL,
    why TEXT NOT NULL
) STRICT;

INSERT INTO foe_reach (seen_foe, reach, why) VALUES
    (3876, 144, '13 plain attacks of 5 Afflicted Bulls were from at most 131, hand to hand'),
    (3964, 144, '14 plain attacks were from at most 93, hand to hand'),
    (3968, 740, '24 plain attacks of 10 were from at most 790, and 90% from at most 701'),
    (3997, 740, '43 plain attacks of 27 were from at most 782, and 90% from at most 592');
