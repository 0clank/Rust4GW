-- What foes hold and wear, all in one place

CREATE TABLE weapon_code (
    -- What the low byte of the recorded measure 'weapon' means. The byte above it only shows how somebody stands
    code INTEGER PRIMARY KEY,
    kind TEXT NOT NULL -- as in weapon. The game does not tell a wand from a staff here
) STRICT;

INSERT INTO weapon_code (code, kind) VALUES
    (1, 'bow'), (2, 'axe'), (3, 'hammer'), (4, 'daggers'), (5, 'scythe'), (6, 'spear'), (7, 'sword'),
    (8, 'wand'), (9, 'wand'), (10, 'wand'), (11, 'wand'), (12, 'wand'), (13, 'wand'), (14, 'wand');

CREATE VIEW foe_equipment AS
    -- One row for each weapon that a recorded kind of foe was seen with in hard mode at a level. weapon is nothing
    -- for claws, teeth and the like. No weapon_source: not recorded, which is mostly so for creatures that hold nothing. No armor: the
    -- simulation takes the usual one of its level and profession. What it holds in the other hand is not known
    WITH held AS (
        SELECT seen_stats.seen_foe, seen_stats.level, weapon_code.kind, sum(seen_value.count) AS times
        FROM seen_value
        JOIN seen_stats ON seen_stats.id = seen_value.stats AND seen_stats.hard = 1
        LEFT JOIN weapon_code ON weapon_code.code = CAST(seen_value.value AS INTEGER) & 255
        WHERE seen_value.measure = 'weapon'
        GROUP BY seen_stats.seen_foe, seen_stats.level, weapon_code.kind
    ), best AS (
        SELECT kind, min(least_damage) AS least_damage, max(most_damage) AS most_damage FROM weapon GROUP BY kind
    ), met AS (
        SELECT DISTINCT seen_foe, level FROM seen_stats WHERE hard = 1
    )
    SELECT seen_foe.model, seen_foe.name, seen_foe.profession, met.level,
        held.kind AS weapon,
        held.times, -- how often this weapon was seen
        CASE WHEN held.times IS NOT NULL THEN 'recorded' END AS weapon_source,
        best.least_damage, best.most_damage, -- of the best weapon of this kind, without the 5 more in hard mode
        coalesce(foe_weapon.percent, 100) AS damage_percent, -- so strong are its attacks compared with that
        foe_weapon.why AS damage_source,
        foe_reach.reach, -- only if it is less than that of the weapon
        coalesce(seen_armor.armor, foe_armor.armor) AS armor, -- recorded: against lightning. Wiki: against blunt damage in normal mode
        CASE WHEN seen_armor.armor IS NOT NULL THEN 'recorded' WHEN foe_armor.armor IS NOT NULL THEN 'wiki' END AS armor_source
    FROM met
    JOIN seen_foe ON seen_foe.model = met.seen_foe
    LEFT JOIN held ON held.seen_foe = met.seen_foe AND held.level = met.level
    LEFT JOIN best ON best.kind = held.kind
    LEFT JOIN foe_weapon ON foe_weapon.seen_foe = met.seen_foe AND foe_weapon.level = met.level
    LEFT JOIN foe_reach ON foe_reach.seen_foe = met.seen_foe
    LEFT JOIN seen_armor ON seen_armor.model = met.seen_foe
    LEFT JOIN foe_armor ON foe_armor.foe = seen_foe.foe AND foe_armor.damage_type = 'blunt';
