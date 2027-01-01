-- The ground before the four spirits of Sunjiang District, as one recording of the mission shows it. None of it has an effect of its own, so each
-- one is known by the condition that it gives. In ground_effect_does, a condition with 'stepping on it' is only for whoever comes there, and not
-- for those who stay. With every in ground_effect, all who are there get it again each time that so many seconds have passed since the first one came

-- 1: foes can stand on it. for_whom says who of the others gets it
ALTER TABLE ground_effect ADD COLUMN spares_foes INTEGER NOT NULL DEFAULT 0;

INSERT OR IGNORE INTO game_skill (id, name) VALUES (478, 'Bleeding'), (480, 'Burning'), (484, 'Poison'), (485, 'Dazed');

INSERT INTO ground_effect (game_skill, lasts, every, for_whom, spares_foes, note, source) VALUES
    (478, 10, NULL, 'all', 1, 'Spikes before the spirit in the east of Sunjiang District. 8 foes stood on them in a recording, one for 74 looks, and '
        || 'none got it, but heroes, minions and allies did. It showed bleeding on minions too, and the wiki says that they cannot bleed',
        'https://wiki.guildwars.com/wiki/Sunjiang_District'),
    (480, 3, NULL, 'all', 1, 'Cracks with flames before the spirit in the south of Sunjiang District. 5 foes walked over them in a recording '
        || 'without getting it', 'https://wiki.guildwars.com/wiki/Sunjiang_District'),
    (484, 5, 3, 'all', 0, 'The water around the hill of the spirit in the north of Sunjiang District. In a recording it poisoned two foes too',
        'https://wiki.guildwars.com/wiki/Sunjiang_District'),
    (485, 10, NULL, 'all', 1, 'Plates with gas before the spirit in the west of Sunjiang District. 9 foes walked over them in a recording '
        || 'without getting it', 'https://wiki.guildwars.com/wiki/Sunjiang_District');

INSERT INTO ground_effect_does (game_skill, place, what, amount, of, starts_on) VALUES
    (478, 1, 'condition', 10, 'bleeding', 'stepping on it'), (478, 2, 'condition', 10, 'crippled', 'stepping on it'),
    (480, 1, 'condition', 3, 'burning', 'stepping on it'), (480, 2, 'condition', 3, 'crippled', 'stepping on it'),
    (484, 1, 'condition', 5, 'poison', 'stepping on it'),
    (485, 1, 'condition', 10, 'dazed', 'stepping on it');

-- Each trap is a plate in the ground with a plane of its own. How near to its middle one has to come is from the recording
INSERT INTO ground_effect_place (map, game_skill, x, y, radius, source)
SELECT 220, column1, column2, column3, column4, column5 FROM (VALUES
    (480, -516, -3534, 150, 'A recording: it worked up to 150 from the middle of the plate, and not from 190 on'),
    (480, -252, -2913, 150, 'As the others'), (480, 339, -3498, 150, 'As the others'), (480, 434, -6554, 150, 'As the others'),
    (480, -24, -7256, 150, 'As the others'), (480, -395, -6181, 150, 'As the others'),
    (485, -6871, 4041, 190, 'A recording: it worked up to 175 from the middle of the plate, and not from 215 on'),
    (485, -5647, 4809, 190, 'As the others'), (485, -5733, 2680, 190, 'As the others'), (485, -4521, 2343, 190, 'As the others'),
    (485, -3682, 3690, 190, 'As the others'), (485, -3747, 5085, 190, 'As the others'), (485, -3693, 2284, 190, 'As the others'),
    (478, 6350, -758, 165, 'A recording: it worked up to 150 from the middle of the plate, and not from 187 on'),
    (478, 6110, -197, 165, 'As the others'), (478, 5645, 296, 165, 'As the others'), (478, 6289, 672, 165, 'As the others'),
    (478, 6817, 462, 165, 'As the others'), (478, 7055, -220, 165, 'As the others'),
    (484, 960, 6700, 600, 'A recording: the edge that fits all who came in and who stayed dry. It is not where the ground is low'),
    (484, 1990, 6630, 600, 'As the other one. The wiki has the water all around the hill, but nobody was in the north and east of it'),
    (484, 255, 5890, 455, 'A recording: where two foes were poisoned on their walk. One of them also was at -684, 6373, and how far that goes is not known')
);

INSERT INTO ground_effect_area (game_skill, location)
SELECT column1, location.id FROM (VALUES (478), (480), (484), (485)) JOIN location ON location.name = 'Sunjiang District'
JOIN area ON area.location = location.id AND area.type = 'Mission';

-- https://wiki.guildwars.com/wiki/Spirit_of_Portals
INSERT OR IGNORE INTO foe_habit (foe, habit) SELECT id, 'never_moves' FROM foe WHERE name = 'Spirit of Portals';
