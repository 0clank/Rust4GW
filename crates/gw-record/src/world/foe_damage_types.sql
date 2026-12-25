-- The kind of damage of what foes hold, and which maps are only half known

ALTER TABLE weapon_code ADD COLUMN damage_type TEXT; -- as in damage_type. Those of 1 to 7 are the usual ones, which upgrades can change

UPDATE weapon_code SET damage_type = CASE code
    WHEN 1 THEN 'piercing' WHEN 2 THEN 'slashing' WHEN 3 THEN 'blunt' WHEN 4 THEN 'piercing' WHEN 5 THEN 'slashing'
    WHEN 6 THEN 'piercing' WHEN 7 THEN 'slashing' WHEN 8 THEN 'chaos' WHEN 9 THEN 'cold' WHEN 10 THEN 'dark'
    WHEN 11 THEN 'earth' WHEN 12 THEN 'lightning' WHEN 13 THEN 'fire' WHEN 14 THEN 'holy' END;

ALTER TABLE seen_item ADD COLUMN damage_type TEXT; -- as in damage_type. Nothing for shields and the like

UPDATE seen_item SET damage_type = CASE substr(mods, instr(mods, 'B824') - 4, 4)
    WHEN '0000' THEN 'blunt' WHEN '0001' THEN 'piercing' WHEN '0002' THEN 'slashing' WHEN '0003' THEN 'cold'
    WHEN '0004' THEN 'lightning' WHEN '0005' THEN 'fire' WHEN '0006' THEN 'chaos' WHEN '0007' THEN 'dark'
    WHEN '0008' THEN 'holy' WHEN '000B' THEN 'earth' END
WHERE instr(mods, 'B824') > 4;

CREATE TABLE partly_seen (
    -- By hand: maps of which no recording shows everything yet. Take the row out when there is one that does
    map INTEGER PRIMARY KEY REFERENCES map,
    what TEXT NOT NULL, -- which part was seen
    source TEXT NOT NULL -- and why no more
) STRICT;

DROP VIEW foe_equipment;
CREATE VIEW foe_equipment AS
    -- One row for each weapon and kind of damage that a recorded kind of foe had in hard mode at a level. weapon is nothing for
    -- claws, teeth and the like. No times and no shown: neither its weapon nor its items were recorded, which is mostly so for
    -- creatures that hold nothing. No armor: the simulation takes the usual one of its level and profession
    WITH fought AS (
        SELECT seen_stats.seen_foe, seen_stats.level, weapon_code.kind, weapon_code.damage_type, sum(seen_value.count) AS times
        FROM seen_value
        JOIN seen_stats ON seen_stats.id = seen_value.stats AND seen_stats.hard = 1
        LEFT JOIN weapon_code ON weapon_code.code = CAST(seen_value.value AS INTEGER) & 255
        WHERE seen_value.measure = 'weapon'
        GROUP BY seen_stats.seen_foe, seen_stats.level, weapon_code.kind, weapon_code.damage_type
    ), had AS (
        -- weapon_code has no staves
        SELECT seen_stats.seen_foe, seen_stats.level, seen_item.id, seen_item.kind,
            CASE seen_item.kind WHEN 'staff' THEN 'wand' ELSE seen_item.kind END AS like_kind,
            seen_item.damage_type, seen_item.least_damage, seen_item.most_damage, seen_item.armor, sum(seen_holding.count) AS shown
        FROM seen_holding
        JOIN seen_stats ON seen_stats.id = seen_holding.stats AND seen_stats.hard = 1
        JOIN seen_holding_item ON seen_holding_item.holding = seen_holding.id
        JOIN seen_item ON seen_item.id = seen_holding_item.item
        GROUP BY seen_stats.seen_foe, seen_stats.level, seen_item.id
    ), item AS (
        SELECT seen_foe, level, like_kind, group_concat(DISTINCT kind) AS kind, damage_type, sum(shown) AS shown,
            min(least_damage) AS least_damage, max(most_damage) AS most_damage
        FROM had WHERE damage_type IS NOT NULL GROUP BY seen_foe, level, like_kind, damage_type
    ), other_hand AS (
        SELECT seen_foe, level, group_concat(kind || ' ' || shown, ', ') AS items, max(armor) AS armor
        FROM (SELECT seen_foe, level, kind, sum(shown) AS shown, max(armor) AS armor FROM had
            WHERE kind IN ('shield', 'focus') GROUP BY seen_foe, level, kind)
        GROUP BY seen_foe, level
    ), looked AS (
        SELECT seen_stats.seen_foe, seen_stats.level, sum(seen_holding.count) AS times
        FROM seen_holding JOIN seen_stats ON seen_stats.id = seen_holding.stats AND seen_stats.hard = 1
        GROUP BY seen_stats.seen_foe, seen_stats.level
    ), held AS (
        -- What somebody fought with, and what was only seen in its hands. The item tells the kind of damage better than the code,
        -- but for wands and staves both tell the same
        SELECT fought.seen_foe, fought.level, fought.kind AS like_kind, fought.damage_type, fought.times
        FROM fought
        WHERE NOT EXISTS (SELECT 1 FROM item WHERE item.seen_foe = fought.seen_foe AND item.level = fought.level
            AND item.like_kind IS fought.kind AND fought.kind IS NOT 'wand')
        UNION ALL
        SELECT item.seen_foe, item.level, item.like_kind, item.damage_type,
            (SELECT times FROM fought WHERE fought.seen_foe = item.seen_foe AND fought.level = item.level
                AND fought.kind IS item.like_kind AND (fought.kind IS NOT 'wand' OR fought.damage_type = item.damage_type))
        FROM item
        WHERE item.like_kind IS NOT 'wand' OR NOT EXISTS (SELECT 1 FROM fought WHERE fought.seen_foe = item.seen_foe
            AND fought.level = item.level AND fought.kind = 'wand' AND fought.damage_type = item.damage_type)
    ), best AS (
        SELECT kind, min(least_damage) AS least_damage, max(most_damage) AS most_damage FROM weapon GROUP BY kind
    ), met AS (
        SELECT DISTINCT seen_foe, level FROM seen_stats WHERE hard = 1
    )
    SELECT seen_foe.model, seen_foe.name, seen_foe.profession, met.level,
        coalesce(item.kind, held.like_kind) AS weapon, -- wand: it can be a staff if no item was shown
        held.damage_type,
        held.times, -- how often one fought with this weapon
        item.shown, -- how many of those that were looked at had it
        looked.times AS looked_at,
        coalesce(item.least_damage, best.least_damage) AS least_damage, -- without the 5 more in hard mode
        coalesce(item.most_damage, best.most_damage) AS most_damage,
        CASE WHEN item.most_damage IS NOT NULL THEN 'recorded'
            WHEN best.most_damage IS NOT NULL THEN 'estimate: the best weapon of this kind' END AS damage_source,
        coalesce(foe_weapon.percent, 100) AS damage_percent, -- so strong are its attacks compared with that
        foe_weapon.why AS percent_source,
        foe_reach.reach, -- only if it is less than that of the weapon
        other_hand.items AS other_hand, -- and how many of those that were looked at had it
        other_hand.armor AS shield_armor,
        coalesce(seen_armor.armor, foe_armor.armor) AS armor, -- recorded: against lightning. Wiki: against blunt damage in normal mode
        CASE WHEN seen_armor.armor IS NOT NULL THEN 'recorded' WHEN foe_armor.armor IS NOT NULL THEN 'wiki' END AS armor_source
    FROM met
    JOIN seen_foe ON seen_foe.model = met.seen_foe
    LEFT JOIN held ON held.seen_foe = met.seen_foe AND held.level = met.level
    LEFT JOIN item ON item.seen_foe = met.seen_foe AND item.level = met.level
        AND item.like_kind IS held.like_kind AND item.damage_type = held.damage_type
    LEFT JOIN looked ON looked.seen_foe = met.seen_foe AND looked.level = met.level
    LEFT JOIN other_hand ON other_hand.seen_foe = met.seen_foe AND other_hand.level = met.level
    LEFT JOIN best ON best.kind = held.like_kind
    LEFT JOIN foe_weapon ON foe_weapon.seen_foe = met.seen_foe AND foe_weapon.level = met.level
    LEFT JOIN foe_reach ON foe_reach.seen_foe = met.seen_foe
    LEFT JOIN seen_armor ON seen_armor.model = met.seen_foe
    LEFT JOIN foe_armor ON foe_armor.foe = seen_foe.foe AND foe_armor.damage_type = 'blunt';
