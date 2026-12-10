use dungeoneer_types::equipment::armor::ArmorStats;

// TODO: Need to be fixed for special features, ex Draconic Resiliance
pub fn armor_class(body: Option<&ArmorStats>, shield: Option<&ArmorStats>, dex_mod: i64) -> i64 {
    let body_ac = match body {
        None => 10 + dex_mod,
        Some(a) => {
            let ac = &a.armor_class;
            let dex = match (ac.dex_bonus, ac.max_bonus) {
                (false, _) => 0,
                (true, None) => dex_mod,
                (true, Some(max)) => dex_mod.min(max as i64),
            };
            ac.base as i64 + dex
        }
    };
    body_ac + shield.map_or(0, |s| s.armor_class.base as i64)
}
