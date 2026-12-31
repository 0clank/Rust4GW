exec(open('../edit1.py',encoding='utf8').read().split("sub('crates/gw-core")[0])
sub('crates/gw-simulate/src/weapons.rs',[
("""        assert!(monitor.is_weak);
    }
""","""        assert!(monitor.is_weak);
    }

    /// Recorded in hard mode: what Frozen Elementals and the necromancers of the Shiro'ken did to spirits and minions. Neither had a
    /// critical hit in 25 or more.
    #[test]
    fn creatures_without_a_rank_hit_by_their_level_if_they_hit_hard() {
        let of = |level, points: &[(&str, u32)]| {
            let numbers = Numbers {
                hard: true,
                level,
                plain_damage: points
                    .iter()
                    .map(|(points, count)| ((*points).to_owned(), *count))
                    .collect(),
                ..seen("512", "1.75", (25, 0))
            };
            foe(&numbers, Profession::Elementalist)
        };
        let frozen = of(26, &[("23", 6), ("35", 8), ("51", 4)]);
        assert_eq!((frozen.is_weak, frozen.attribute.clone()), (false, None));
        // So they do more in hard mode, as wands do
        assert!(frozen.in_hard_mode().harder.is_some());
        let shiroken = of(30, &[("0", 11), ("4", 3), ("6", 4)]);
        assert!(shiroken.is_weak && shiroken.attribute.is_some());
        assert_eq!(shiroken.in_hard_mode().harder, None);
    }
"""),
])
