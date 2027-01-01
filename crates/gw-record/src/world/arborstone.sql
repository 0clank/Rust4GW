-- The ground of the mission Arborstone, as one recording of it in hard mode shows it

ALTER TABLE ground_effect ADD COLUMN every_at_most REAL; -- with every, each time between the two passes before it comes again. Nothing: always every
ALTER TABLE ground_effect ADD COLUMN after REAL; -- so many seconds after it came to somebody it does something, wherever that one is then. Nothing: at once
ALTER TABLE ground_effect ADD COLUMN percent INTEGER NOT NULL DEFAULT 100 CHECK (percent BETWEEN 1 AND 100); -- so many of those who are there get it each time

-- In ground_effect_does, 'damage' and 'interrupt' come with 'stepping on it', or with 'each time' to all who are there
INSERT OR IGNORE INTO game_skill (id, name) VALUES (1103, 'Cathedral Collapse'), (1174, 'Cathedral Collapse');

INSERT INTO ground_effect (game_skill, every, every_at_most, after, percent, for_whom, spares_foes, note, source) VALUES
    (1103, 6, NULL, 1.95, 100, 'all', 1, 'Rocks that fall on some stairs and bridges once the Urn of Saint Viktor was taken. The wiki only knows that the whole party '
        || 'is hit at a regular rate. In a recording whoever came to one of six places was hit 1.95 s later, also if it had left meanwhile, and all who '
        || 'were there again every 6 s. No foe was hit in 7 minutes, and no spirit, but minions and Danika were',
        'https://wiki.guildwars.com/wiki/Cathedral_Collapse'),
    (1174, 11, 27.5, NULL, 80, 'all', 1, 'The same rocks anywhere in the cathedral. In a recording they came 23 times in 7 minutes, 11 to 27.5 s after the time '
        || 'before, and each time hit about 80% of the party wherever it was', 'https://wiki.guildwars.com/wiki/Cathedral_Collapse');

INSERT INTO ground_effect_does (game_skill, place, what, amount, starts_on) VALUES
    (1103, 1, 'damage', 35, 'stepping on it'), (1103, 2, 'interrupt', 1, 'stepping on it'),
    (1174, 1, 'damage', 35, 'each time'), (1174, 2, 'interrupt', 1, 'each time');

INSERT INTO ground_effect_place (map, game_skill, x, y, radius, low, high, is_guess, source)
SELECT 218, column1, column2, column3, column4, column5, column6, column7, column8 FROM (VALUES
    (1103, -1583, -4031, 620, NULL, NULL, 0, 'A recording: the circle that fits all 254 looks at somebody with the effect, and the 798 others near it, but for 6'),
    (1103, 6360, -7073, 380, NULL, NULL, 0, 'As the others'), (1103, 5747, -8176, 740, NULL, NULL, 0, 'As the others'),
    (1103, 6935, -12446, 380, NULL, NULL, 0, 'As the others'), (1103, 8832, -14384, 540, NULL, NULL, 0, 'As the others'),
    (1103, 9974, -15695, 500, NULL, NULL, 0, 'As the others. Nobody has recorded the ways out in the north and the south, which may have more of them'),
    (1174, 0, 0, 60000, NULL, NULL, 0, 'A recording: it came wherever the party was, so this is the whole map'),
    (1280, -5000, -800, NULL, -30, 8, 0, 'A recording: on the low ground around the urn')
);

UPDATE ground_effect SET lasts = 10, every = 6, note = 'In a recording of Arborstone it was given every 6 s and stayed for 10 s, also outside. '
    || 'Somebody who was there for 6 s had it in 90% of the looks' WHERE game_skill = 1280;
