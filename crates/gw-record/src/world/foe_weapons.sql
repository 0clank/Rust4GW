-- How strong the weapons of foes are

CREATE TABLE foe_weapon (
    -- Recorded in hard mode: percent of the damage of the usual weapon of its type. The wiki has no numbers for weapons of foes.
    -- Only kinds with 15 hits or more that clearly differ. With few hits the number is closer to 100 than the hits were
    seen_foe INTEGER NOT NULL, -- its number in the game
    level INTEGER NOT NULL,
    percent INTEGER NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (seen_foe, level)
) STRICT, WITHOUT ROWID;

INSERT INTO foe_weapon (seen_foe, level, percent, why) VALUES
    (3824, 23, 155, '26 plain attacks on spirits and minions did 1.82 times what the usual weapon does'),
    (3874, 24, 150, '24 plain attacks on spirits and minions did 1.74 times what the usual weapon does'),
    (3917, 24, 125, '99 plain attacks on spirits and minions did 1.26 times what the usual weapon does'),
    (3919, 24, 80, '23 plain attacks on spirits and minions did 0.75 times what the usual weapon does'),
    (3947, 23, 165, '45 plain attacks on spirits and minions did 1.84 times what the usual weapon does'),
    (3962, 22, 150, '22 plain attacks on spirits and minions did 1.78 times what the usual weapon does'),
    (3975, 22, 35, '19 plain attacks on spirits and minions did 0.22 times what the usual weapon does'),
    (3997, 24, 120, '16 plain attacks on spirits and minions did 1.39 times what the usual weapon does'),
    (4002, 22, 75, '28 plain attacks on spirits and minions did 0.70 times what the usual weapon does'),
    (4005, 25, 120, '15 plain attacks on spirits and minions did 1.36 times what the usual weapon does'),
    (4242, 26, 70, '134 plain attacks on spirits and minions did 0.70 times what the usual weapon does'),
    (4245, 26, 115, '39 plain attacks on spirits and minions did 1.21 times what the usual weapon does'),
    (4246, 26, 130, '46 plain attacks on spirits and minions did 1.37 times what the usual weapon does'),
    (4248, 26, 125, '152 plain attacks on spirits and minions did 1.28 times what the usual weapon does');
