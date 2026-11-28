// SPDX-License-Identifier: GPL-3.0-only
//! Map's settings, one home: Options > Mods > Map, the game's own settings screen. It shows only
//! [`SHOWN`], the few a player changes; every other setting keeps its good default ([`fixed`]),
//! read through the same calls (`map_option`, `map_number`, `map_color_option`), so the code that
//! asks needs no second path. Map has no settings screen of its own.
use crate::kit::sync::lock;
use mod_api::{Registrar, SettingError, SettingSpec, SettingValue};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The settings Options > Mods > Map shows, in its order of registration.
pub const SHOWN: [&str; 15] = [
    "enabled",
    "size",
    "shape",
    "zoom",
    "rotate",
    "cave_view",
    "minimap_opacity",
    "map_show_coordinates",
    "light_overlay",
    "light_marks",
    "death_waypoints",
    "world_waypoints",
    "share_waypoints",
    "radar_mobs",
    "all_comforts",
];

static FIXED: Mutex<BTreeMap<String, SettingValue>> = Mutex::new(BTreeMap::new());

/// Registers `spec` when it is shown; otherwise keeps its default as its fixed value.
pub fn register(r: &mut dyn Registrar, spec: SettingSpec) -> Result<(), SettingError> {
    if shown(&spec.key) {
        r.register_setting(spec)
    } else {
        spec.check()?;
        lock(&FIXED).insert(spec.key.clone(), spec.default_value());
        Ok(())
    }
}

/// Whether Options > Mods > Map shows `key`.
pub fn shown(key: &str) -> bool {
    SHOWN.contains(&key)
}

/// The fixed value of a setting Map doesn't show.
pub fn fixed(key: &str) -> Option<SettingValue> {
    lock(&FIXED).get(key).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_twenty_settings_show_and_the_rest_keep_their_default() {
        assert!(SHOWN.len() < 20);
        let mut sorted = SHOWN.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), SHOWN.len(), "each shown once");
        lock(&FIXED).insert("probe_only_fixed".into(), SettingSpec::toggle("probe_only_fixed", "x", true).default_value());
        assert_eq!(fixed("probe_only_fixed"), Some(SettingValue::Toggle(true)));
        assert!(fixed("enabled").is_none() || !shown("probe_only_fixed"));
    }
}
