-- The mission The Eternal Grove: its ground as one recording in hard mode shows it, and what its wiki pages say about the Siege Turtles

INSERT OR IGNORE INTO game_skill (id, name) VALUES (1102, 'Aura of the Grove'), (1186, 'Siege Turtle Attack (The Eternal Grove)'),
    (1187, 'Siege Turtle Attack (Fort Aspenwood)'), (1188, 'Siege Turtle Attack (Gyala Hatchery)');

INSERT INTO ground_effect (game_skill, for_whom, note, source) VALUES
    (1102, 'all', 'Inside of the gates of the grove. The wiki says that all creatures there move 25% faster, and so do foes',
        'https://wiki.guildwars.com/wiki/Aura_of_the_Grove');
-- percent, as for moves_at
INSERT INTO ground_effect_does (game_skill, place, what, amount) VALUES (1102, 1, 'faster_move', 25);
INSERT INTO ground_effect_place (map, game_skill, x, y, radius, source) VALUES
    (222, 1102, 8300, 7700, 2300, 'A recording: the circle that fits all 51,564 looks at somebody of the party with the effect and the 19,116 without it');

-- The three have the same name in the wiki, and each page says for which map it is
INSERT OR IGNORE INTO skill_game_id (game_skill, skill)
SELECT column1, skill.id FROM (VALUES (1186, '(The_Eternal_Grove)'), (1187, '(Fort_Aspenwood)'), (1188, '(Gyala_Hatchery)'))
JOIN skill ON skill.name = 'Siege Turtle Attack' AND skill.source LIKE '%' || column2;
UPDATE foe_skill SET skill = (SELECT it.id FROM skill AS it WHERE it.name = 'Siege Turtle Attack' AND it.source LIKE '%(' || replace(foe_skill.only_if, ' ', '_') || ')')
WHERE foe IN (SELECT id FROM foe WHERE name = 'Siege Turtle') AND skill IN (SELECT id FROM skill WHERE name = 'Siege Turtle Attack')
    AND only_if IN ('Fort Aspenwood', 'The Eternal Grove', 'Gyala Hatchery');

-- https://wiki.guildwars.com/wiki/The_Eternal_Grove: the Afflicted attack the Luxons and the Siege Turtles that are left, and these attack them
INSERT INTO foe_rival (location, one, other, hard_only, source)
SELECT id, column1, 'Afflicted', 0, 'https://wiki.guildwars.com/wiki/The_Eternal_Grove' FROM (VALUES ('Luxon'), ('Siege Turtle'))
JOIN location ON location.name = 'The Eternal Grove';

INSERT INTO npc_prey (location, name, why)
SELECT id, 'Tree Singer', 'Luxons and Afflicted killed 4 of 12. They only use Death Nova' FROM location WHERE name = 'The Eternal Grove';
