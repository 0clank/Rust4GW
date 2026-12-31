-- Traps in the ground that go on and off, and what happens at once to whoever steps on them

ALTER TABLE ground_effect ADD COLUMN works REAL; -- it works for so many seconds, then rests, and so on. Nothing: it never rests
ALTER TABLE ground_effect ADD COLUMN rests REAL; -- seconds. A recording shows the effect meanwhile too

UPDATE ground_effect SET works = 4, rests = 4, note = 'Touching the right vase turns it off, and in the mission Panaku does. The wiki has 20 damage each second. A '
    || 'recording of Raisu Palace shows 15 each time, at once to whoever steps on it and then each second, but only for a part of the time: about 4 '
    || 'of 8 s fit 27 hits and 21 times without one best'
WHERE game_skill = 1105;
UPDATE ground_effect_does SET amount = 15 WHERE game_skill = 1105;
INSERT INTO ground_effect_does (game_skill, place, what, amount, of, starts_on) VALUES (1105, 2, 'health_loss', 15, NULL, 'stepping on it');

-- The four traps in the corridor before Defiant Ancient Sseer, each as wide as the corridor
INSERT INTO ground_effect_place (map, game_skill, x, y, radius, source)
SELECT 225, 1105, trap.column1, across.column1, 150,
    'A recording of the mission. The wiki says that nothing happens to those who stay on the carpet, but in the recording the traps go across it too'
FROM (VALUES (17345), (18845), (20390), (21710)) AS trap, (VALUES (20), (180), (340), (500), (660)) AS across;
