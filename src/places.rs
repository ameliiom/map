// SPDX-License-Identifier: GPL-3.0-only
//! Places both players see on their maps without making them: each player's bed (their respawn
//! point), their tamed pets where last seen, and the sites (a village, a temple, a monument, a
//! stronghold, a trial chamber, an ancient city) either of you entered first.
//!
//! The server finds them ([`server_tick`]) and keeps them in the shared waypoints' store
//! (`points.rs`) as kinds of their own, so they persist with the world and travel as deltas the way
//! shared waypoints do, to every player, their own owner included. Nobody edits them: a bed moves
//! when its player sleeps elsewhere, a pet when it is seen again, and a pet that dies is gone.
//!
//! Entering a site for the first time tells every player on the action bar and awards each one the
//! statistic `map:discoveries`, which Map's data adds to Skills' Exploration tree as a source.
use crate::runtime::Dimension;
use mod_api::{Host, ServerHost, StatType, Text};
#[allow(unused_imports)]
use mod_api::prelude::*;

/// The statistic a discovery awards (its Skills source: `data/map/skills/exploration.json`).
pub const DISCOVERIES: &str = "discoveries";
/// Server ticks between two looks (a second).
const EVERY: u64 = 20;
/// How far around a player pets are looked for, in blocks.
const PET_REACH: f64 = 48.0;
/// A pet's spot is written again only when it moved this far (blocks): no churn while it walks.
const PET_MOVED: i32 = 8;
/// A kept pet this close to a player (blocks) that isn't there any more has left (died, despawned,
/// or walked off: then it is kept again where it is seen next).
const PET_GONE: i32 = 24;
/// A second entry of one kind of site this close (blocks) is the same site.
const SAME_SITE: i32 = 160;

/// What kind of place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bed,
    Pet,
    Site,
}

impl Kind {
    pub fn letter(self) -> char {
        match self {
            Kind::Bed => 'b',
            Kind::Pet => 'p',
            Kind::Site => 's',
        }
    }
}

/// A place as a map draws it: where, and the item its pennant shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: Kind,
    pub dimension: Dimension,
    pub at: [i32; 3],
    /// The item drawn in its pennant (`minecraft:red_bed`, a pet's spawn egg, a site's item).
    pub icon: String,
    /// A pet's name, or its kind's id; a site's structure id; empty for a bed.
    pub name: String,
}

/// The sites a discovery counts, by structure id, with the item their pennant shows.
pub const SITES: &[(&str, &str)] = &[
    ("minecraft:village_plains", "minecraft:bell"),
    ("minecraft:village_desert", "minecraft:bell"),
    ("minecraft:village_savanna", "minecraft:bell"),
    ("minecraft:village_snowy", "minecraft:bell"),
    ("minecraft:village_taiga", "minecraft:bell"),
    ("minecraft:desert_pyramid", "minecraft:sandstone"),
    ("minecraft:jungle_pyramid", "minecraft:mossy_cobblestone"),
    ("minecraft:igloo", "minecraft:snow_block"),
    ("minecraft:swamp_hut", "minecraft:cauldron"),
    ("minecraft:pillager_outpost", "minecraft:crossbow"),
    ("minecraft:mansion", "minecraft:totem_of_undying"),
    ("minecraft:monument", "minecraft:prismarine"),
    ("minecraft:stronghold", "minecraft:ender_eye"),
    ("minecraft:trial_chambers", "minecraft:trial_key"),
    ("minecraft:ancient_city", "minecraft:sculk_shrieker"),
];

/// The item a site's pennant shows; none for a structure that isn't a site.
pub fn site_icon(structure: &str) -> Option<&'static str> {
    SITES.iter().find(|(id, _)| *id == structure).map(|(_, icon)| *icon)
}

/// The translation key of a site's name (`map.site.village_plains`); villages share one.
pub fn site_key(structure: &str) -> String {
    let path = structure.rsplit(':').next().unwrap_or(structure);
    let path = if path.starts_with("village_") { "village" } else { path };
    format!("map.site.{path}")
}

/// Keeps `|` and line breaks out of a field.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '|' | '\n' | '\r' | '\t')).take(48).collect()
}

/// A place as it is kept and travels: `<kind>|<id>|<dimension>|x|y|z|<icon>|<name>`. `id` tells one
/// place of its kind from another for one owner (a pet's UUID, a site's number; `0` for a bed).
pub fn encode(place: &Place, id: &str) -> String {
    let [x, y, z] = place.at;
    format!(
        "{}|{}|{}|{x}|{y}|{z}|{}|{}",
        place.kind.letter(),
        clean(id),
        place.dimension.id(),
        clean(&place.icon),
        clean(&place.name)
    )
}

/// The place back; none for text that isn't one.
pub fn decode(text: &str) -> Option<Place> {
    let mut f = text.split('|');
    let kind = match f.next()? {
        "b" => Kind::Bed,
        "p" => Kind::Pet,
        "s" => Kind::Site,
        _ => return None,
    };
    let _id = f.next()?;
    let dimension = Dimension::from_id(f.next()?);
    let mut at = [0; 3];
    for v in &mut at {
        *v = f.next()?.parse().ok()?;
    }
    let icon = f.next()?.to_owned();
    let name = f.next()?.to_owned();
    if f.next().is_some() || icon.is_empty() {
        return None;
    }
    Some(Place { kind, dimension, at, icon, name })
}

/// The part of an encoded place that names which one it is (`p|<uuid>|`): a newer spot of the
/// same place replaces the older one.
pub fn identity(text: &str) -> Option<&str> {
    let mut cut = text.match_indices('|').nth(1)?.0;
    cut += 1;
    Some(&text[..cut])
}

fn block(at: [f64; 3]) -> [i32; 3] {
    at.map(|v| v.floor() as i32)
}

/// The site a player stands in now: the structure's id when it is a site and the player is
/// inside one of its pieces.
fn site_at(host: &dyn Host, level: mod_api::LevelRef, at: [i32; 3]) -> Option<String> {
    let found = level.structures_at(host, at)?;
    found.into_iter().find(|s| s.in_piece && site_icon(&s.structure).is_some()).map(|s| s.structure)
}

static TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Server tick: beds, pets and sites are looked at once a second.
pub fn server_tick(host: &mut dyn ServerHost) {
    if TICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % EVERY != 0 {
        return;
    }
    let players: Vec<_> = host.players().server_players();
    let mut discoveries: Vec<(String, String)> = Vec::new();
    for p in &players {
        let read: &dyn Host = &*host;
        let uuid = p.uuid();
        let name = p.name(read).unwrap_or_default();
        // The bed: the respawn point, wherever it is; none (the world spawn) removes it.
        let bed = p.respawn_config(read).flatten().map(|c| {
            let place = Place {
                kind: Kind::Bed,
                dimension: Dimension::from_id(&c.position.dimension().to_string()),
                at: { let b = c.position.pos(); [b.x, b.y, b.z] },
                icon: "minecraft:red_bed".into(),
                name: String::new(),
            };
            encode(&place, "0")
        });
        crate::ground::POINTS.with(|store| store.set_place(uuid, &name, "b|0|", bed));
        let (Some(level), Some(at), Some(dimension)) = (p.level(read), p.entity().position(read), p.dimension(read)) else { continue };
        let dimension = Dimension::from_id(&dimension.to_string());
        // Pets around this player, whoever owns them (an owner offline keeps theirs).
        let r = PET_REACH;
        let near = level.entities_in(read, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r]).unwrap_or_default();
        let mut pets = Vec::new();
        for e in near {
            let Some(owner) = read.living(e).and_then(|l| l.owner(read)) else { continue };
            let (Some(kind), Some(spot)) = (e.kind(read), e.position(read)) else { continue };
            let kind = kind.id(read);
            let place = Place {
                kind: Kind::Pet,
                dimension,
                at: block(spot),
                icon: format!("{kind}_spawn_egg"),
                name: e.name(read).unwrap_or_else(|| kind.clone()),
            };
            pets.push((owner, e, place));
        }
        let site = site_at(read, level, block(at));
        let mut here = Vec::new();
        for (owner, e, place) in pets {
            let Some(id) = e.uuid(host) else { continue };
            let id = format!("{id:032x}");
            let owner_name = crate::kit::players::by_uuid(&*host, owner).and_then(|o| o.name(&*host)).unwrap_or_default();
            crate::ground::POINTS.with(|store| store.move_place(owner, &owner_name, &place, &id, PET_MOVED));
            here.push(id);
        }
        // Pets kept close to this player that aren't here any more go.
        crate::ground::POINTS.with(|store| store.sweep_pets(dimension, block(at), PET_GONE, &here));
        // A site entered.
        if let Some(structure) = site {
            let place = Place {
                kind: Kind::Site,
                dimension,
                at: block(at),
                icon: site_icon(&structure).unwrap_or("minecraft:compass").into(),
                name: structure.clone(),
            };
            if crate::ground::POINTS.with(|store| store.discover(&place, &name, SAME_SITE)) == Some(true) {
                discoveries.push((structure, name.clone()));
            }
        }
    }
    // Each new site: every player hears of it and earns the discovery.
    for (structure, finder) in discoveries {
        let line = Text::translate("map.discovered", vec![Text::translate(site_key(&structure), Vec::new()), Text::literal(finder)]);
        let stat = format!("{}:{DISCOVERIES}", crate::runtime::MOD_ID);
        for p in &players {
            let _ = p.action_bar(host, line.clone());
            let _ = p.award_stat(host, StatType::Custom, &stat, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_travels_whole() {
        let place = Place { kind: Kind::Pet, dimension: Dimension::Nether, at: [-5, 64, 300], icon: "minecraft:wolf_spawn_egg".into(), name: "Rex|y".into() };
        let text = encode(&place, "ab");
        assert_eq!(text, "p|ab|minecraft:the_nether|-5|64|300|minecraft:wolf_spawn_egg|Rexy");
        assert_eq!(decode(&text), Some(Place { name: "Rexy".into(), ..place }));
        assert_eq!(identity(&text), Some("p|ab|"));
        assert_eq!(decode("w|whatever"), None);
        assert_eq!(decode("b|0|minecraft:overworld|1|2|3||"), None, "an icon is needed");
    }

    #[test]
    fn sites_have_one_name_per_kind() {
        assert_eq!(site_key("minecraft:village_taiga"), "map.site.village");
        assert_eq!(site_key("minecraft:ancient_city"), "map.site.ancient_city");
        assert_eq!(site_icon("minecraft:stronghold"), Some("minecraft:ender_eye"));
        assert_eq!(site_icon("minecraft:mineshaft"), None);
    }
}

#[cfg(test)]
mod store_tests {
    use super::*;
    use crate::points::Points;

    fn bed(x: i32) -> String {
        encode(&Place { kind: Kind::Bed, dimension: Dimension::Overworld, at: [x, 64, 0], icon: "minecraft:red_bed".into(), name: String::new() }, "0")
    }

    #[test]
    fn a_bed_moves_and_its_owner_sees_it() {
        let mut store = Points::default();
        store.set_place(7, "Ann", "b|0|", Some(bed(1)));
        store.set_place(7, "Ann", "b|0|", Some(bed(1)));
        store.set_place(7, "Ann", "b|0|", Some(bed(9)));
        let (own, _) = store.pending(7, 16);
        assert_eq!(own.iter().filter(|(_, c)| c.alive).count(), 1, "one bed, the newest");
        assert!(own.iter().any(|(_, c)| c.alive && c.point == bed(9)));
        // Her own waypoint list never touches her bed.
        store.replace(7, "Ann", Vec::new());
        assert!(store.pending(8, 16).0.iter().any(|(_, c)| c.alive && c.point == bed(9)));
        store.set_place(7, "Ann", "b|0|", None);
        let after = Points::from_text(&store.to_text());
        assert!(after.pending(8, 16).0.is_empty(), "no bed after it is gone");
    }

    #[test]
    fn a_site_is_found_once_and_kept() {
        let mut store = Points::default();
        let site = |x| Place { kind: Kind::Site, dimension: Dimension::Overworld, at: [x, 70, 0], icon: "minecraft:bell".into(), name: "minecraft:village_plains".into() };
        assert!(store.discover(&site(0), "Ann", SAME_SITE));
        assert!(!store.discover(&site(100), "Bob", SAME_SITE), "the same village");
        assert!(store.discover(&site(1000), "Bob", SAME_SITE), "another village");
        let again = Points::from_text(&store.to_text());
        assert_eq!(again.pending(5, 16).0.len(), 2);
    }

    #[test]
    fn a_pet_is_written_again_only_when_it_moved() {
        let mut store = Points::default();
        let pet = |x| Place { kind: Kind::Pet, dimension: Dimension::Overworld, at: [x, 64, 0], icon: "minecraft:wolf_spawn_egg".into(), name: "Rex".into() };
        store.move_place(7, "Ann", &pet(0), "aa", PET_MOVED);
        let (first, seq) = store.pending(7, 16);
        store.sent(7, seq);
        store.move_place(7, "Ann", &pet(3), "aa", PET_MOVED);
        assert!(store.pending(7, 16).0.is_empty(), "three blocks is no move");
        store.move_place(7, "Ann", &pet(30), "aa", PET_MOVED);
        let moved = store.pending(7, 16).0;
        assert_eq!(first.len(), 1);
        assert_eq!(moved.iter().filter(|(_, c)| c.alive).count(), 1);
        assert_eq!(moved.iter().filter(|(_, c)| !c.alive).count(), 1, "the old spot goes");
    }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;
    use crate::points::Points;

    #[test]
    fn a_pet_not_where_it_was_kept_goes() {
        let mut store = Points::default();
        let pet = Place { kind: Kind::Pet, dimension: Dimension::Overworld, at: [100, 64, 100], icon: "minecraft:wolf_spawn_egg".into(), name: "Rex".into() };
        store.move_place(7, "Ann", &pet, "aa", PET_MOVED);
        let (_, seq) = store.pending(8, 16);
        store.sent(8, seq);
        store.sweep_pets(Dimension::Overworld, [0, 64, 0], PET_GONE, &[]);
        assert!(store.pending(8, 16).0.is_empty(), "far from it: kept");
        store.sweep_pets(Dimension::Overworld, [110, 64, 95], PET_GONE, &["aa".into()]);
        assert!(store.pending(8, 16).0.is_empty(), "there: kept");
        store.sweep_pets(Dimension::Overworld, [110, 64, 95], PET_GONE, &[]);
        let gone = store.pending(8, 16).0;
        assert!(gone.len() == 1 && !gone[0].1.alive, "close and not there: gone");
    }
}
