-- Raisu Palace is the mission and its outpost, as Zen Daijun and Imperial Sanctum are. What the wiki says about the mission was not found

UPDATE map SET location = (SELECT location.id FROM location JOIN area ON area.location = location.id WHERE name = 'Raisu Palace' AND type = 'Mission')
WHERE id = 225 AND EXISTS (SELECT 1 FROM location JOIN area ON area.location = location.id WHERE name = 'Raisu Palace' AND type = 'Mission');
