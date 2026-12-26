-- What weapons, shields and focus items are worth to somebody with fewer ranks than they need. Nobody is kept from holding them, and all
-- upgrades on them work. Of shields it is in weapon.armor_without_the_ranks

ALTER TABLE weapon ADD COLUMN energy_without_the_ranks INTEGER;

UPDATE weapon SET energy_without_the_ranks = 6 WHERE name = 'focus';

INSERT INTO rule VALUES ('damage_without_the_ranks_divided_by', '3');

INSERT INTO note (about, text) VALUES
    ('weapon', 'Without the ranks that they need: https://wiki.guildwars.com/wiki/Requirement. The numbers are those of items that foes drop. Some others are weaker'),
    ('weapon', 'A third of the damage without the ranks: https://wiki.guildwars.com/wiki/Damage_calculation');
