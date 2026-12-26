-- What the kinds of animals are like as pets of level 20, and what they can grow into. Nothing else depends on the kind

ALTER TABLE animal ADD COLUMN damage_type TEXT NOT NULL DEFAULT 'slashing'; -- of its attacks
ALTER TABLE animal ADD COLUMN damage_type_if_dire TEXT; -- only if it is another one
ALTER TABLE animal ADD COLUMN attack_time REAL NOT NULL DEFAULT 2; -- seconds
ALTER TABLE animal ADD COLUMN faster_move INTEGER NOT NULL DEFAULT 25; -- percent, as a pet
ALTER TABLE animal ADD COLUMN each_fourth_attack INTEGER REFERENCES skill; -- it is this skill, and takes its time

CREATE TABLE evolution (
    -- Wiki: what a pet of level 20 has become by the way its master fought. The damage is that with 12 ranks of Beast Mastery
    name TEXT PRIMARY KEY COLLATE NOCASE,
    health INTEGER NOT NULL, -- more or less than any other of its level
    least_damage INTEGER NOT NULL,
    most_damage INTEGER NOT NULL,
    source TEXT NOT NULL
) STRICT, WITHOUT ROWID;

INSERT INTO evolution
SELECT value ->> 0, value ->> 1, value ->> 2, value ->> 3, 'https://wiki.guildwars.com/wiki/Animal_companion'
FROM json_each('[["Hearty", 60, 15, 25], ["Playful", 30, 17, 27], ["Elder", 0, 17, 29], ["Aggressive", -30, 18, 30], ["Dire", -60, 20, 32]]');

UPDATE animal SET damage_type = 'piercing' WHERE name IN ('Black Widow', 'Crane', 'Dune Lizard', 'Flamingo', 'Moa Bird', 'Mountain Eagle',
    'Phoenix', 'Rainbow Phoenix', 'Raven', 'Strider', 'White Crab', 'White Jingle Moa', 'White Moa');
UPDATE animal SET damage_type_if_dire = 'slashing'
WHERE name IN ('Mountain Eagle', 'Rainbow Phoenix', 'Raven', 'White Crab', 'White Moa');
UPDATE animal SET damage_type = 'fire' WHERE name = 'Hound of Balthazar';
UPDATE animal SET attack_time = 1.33, faster_move = 0 WHERE name = 'Racing Beetle';
UPDATE animal SET attack_time = 1.75, faster_move = 0 WHERE name = 'Moss Spider';
UPDATE animal SET attack_time = 1.5 WHERE name = 'Moa Bird';
UPDATE animal SET faster_move = 5 WHERE name = 'Tiger';
UPDATE animal SET each_fourth_attack = (SELECT id FROM skill WHERE name = 'Brutal Mauling') WHERE name = 'Black Bear';

INSERT INTO note (about, text) VALUES
    ('animal', 'As pets: https://wiki.guildwars.com/wiki/Animal_companion, and the damage types from the page of each kind. The page of the Strider is that of the Moa Bird, and nothing was found about the Snow Wolf, so that it has the slashing damage of all other wolves'),
    ('animal', 'https://wiki.guildwars.com/wiki/Attack_speed has 2 s for all pets but the Racing Beetle. https://wiki.guildwars.com/wiki/User:Praise/Pet_Damage measured less for the Moa Bird and the Moss Spider as well, and that the Tiger is hardly faster than others');
