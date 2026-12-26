-- Skills such as Endure Pain change the health of foes, and many walk on when a fight begins

DROP VIEW seen_usual;

CREATE VIEW seen_usual AS
    -- the usual value of each number of each recorded foe: the most frequent one. Of max_health the lowest that is more than half as
    -- frequent, because the others contain skills such as Endure Pain, and of speed only running, because many walk on in a fight
    SELECT seen_foe.model, seen_foe.name, seen_stats.map, seen_stats.hard, seen_stats.level, of_all.measure,
        of_all.value, of_all.count
    FROM (
        SELECT *, row_number() OVER (
            PARTITION BY stats, measure
            ORDER BY CASE WHEN measure = 'max_health' THEN CAST(value AS INTEGER) ELSE -count END
        ) AS place
        FROM (SELECT *, max(count) OVER (PARTITION BY stats, measure) AS most FROM seen_value)
        WHERE (measure <> 'speed' OR CAST(value AS INTEGER) > 250) AND (measure <> 'max_health' OR count * 2 > most)
    ) AS of_all
    JOIN seen_stats ON seen_stats.id = of_all.stats
    JOIN seen_foe ON seen_foe.model = seen_stats.seen_foe
    WHERE of_all.place = 1;
