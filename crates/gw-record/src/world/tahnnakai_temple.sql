-- Tahnnakai Temple is the mission and its outpost, as Raisu Palace is. What the wiki says about the mission was not found

UPDATE map SET location = (SELECT location.id FROM location JOIN area ON area.location = location.id WHERE name = 'Tahnnakai Temple' AND type = 'Mission')
WHERE id = 217 AND EXISTS (SELECT 1 FROM location JOIN area ON area.location = location.id WHERE name = 'Tahnnakai Temple' AND type = 'Mission');
