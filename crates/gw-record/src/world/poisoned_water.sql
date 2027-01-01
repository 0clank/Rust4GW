-- The rest of the poisoned water of Sunjiang District, and what was counted wrongly in sunjiang_district.sql

INSERT INTO ground_effect_place (map, game_skill, x, y, high, is_guess, source) VALUES
    (220, 484, 600, 6000, -23, 1, 'https://wiki.guildwars.com/wiki/Sunjiang_District: "a small hill surrounded with poisoned water". Taken for the low '
        || 'and flat ground around the hill. In a recording nobody stayed dry on it, but outside of the circles only two looks at foes tell so');

UPDATE ground_effect_place SET source = 'A recording: where two foes were poisoned on their walk' WHERE map = 220 AND game_skill = 484 AND x = 255;
UPDATE ground_effect SET note = replace(note, '8 foes stood on them in a recording, one for 74 looks', '7 foes stood on them in a recording, one for 43 looks')
    WHERE game_skill = 478;
UPDATE ground_effect SET note = replace(note, '9 foes walked over them', '12 foes walked over them') WHERE game_skill = 485;
UPDATE ground_effect SET note = note || '. One foe was also poisoned far from it, in the moment in which two minions died beside it' WHERE game_skill = 484;
