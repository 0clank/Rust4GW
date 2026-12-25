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
    (3819, 23, 125, '24 plain attacks on spirits and minions did 1.38 times what the usual weapon does'),
    (3822, 24, 135, '19 plain attacks on spirits and minions did 1.61 times what the usual weapon does'),
    (3824, 23, 150, '26 plain attacks on spirits and minions did 1.73 times what the usual weapon does'),
    (3869, 26, 125, '53 plain attacks on spirits and minions did 1.28 times what the usual weapon does'),
    (3874, 24, 165, '24 plain attacks on spirits and minions did 2.00 times what the usual weapon does'),
    (3877, 26, 130, '17 plain attacks on spirits and minions did 1.56 times what the usual weapon does'),
    (3905, 26, 125, '31 plain attacks on spirits and minions did 1.33 times what the usual weapon does'),
    (3917, 24, 125, '99 plain attacks on spirits and minions did 1.26 times what the usual weapon does'),
    (3919, 24, 85, '30 plain attacks on spirits and minions did 0.79 times what the usual weapon does'),
    (3941, 28, 135, '17 plain attacks on spirits and minions did 1.57 times what the usual weapon does'),
    (3950, 22, 155, '28 plain attacks on spirits and minions did 1.85 times what the usual weapon does'),
    (3962, 22, 140, '22 plain attacks on spirits and minions did 1.63 times what the usual weapon does'),
    (3965, 22, 120, '26 plain attacks on spirits and minions did 1.26 times what the usual weapon does'),
    (3975, 22, 35, '19 plain attacks on spirits and minions did 0.19 times what the usual weapon does'),
    (3997, 24, 115, '21 plain attacks on spirits and minions did 1.20 times what the usual weapon does'),
    (4002, 22, 75, '28 plain attacks on spirits and minions did 0.67 times what the usual weapon does'),
    (4005, 25, 125, '28 plain attacks on spirits and minions did 1.34 times what the usual weapon does'),
    (4242, 26, 85, '192 plain attacks on spirits and minions did 0.83 times what the usual weapon does'),
    (4245, 26, 115, '52 plain attacks on spirits and minions did 1.17 times what the usual weapon does'),
    (4246, 26, 125, '59 plain attacks on spirits and minions did 1.31 times what the usual weapon does'),
    (4248, 26, 130, '152 plain attacks on spirits and minions did 1.32 times what the usual weapon does');
