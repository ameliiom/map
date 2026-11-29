// SPDX-License-Identifier: GPL-3.0-only
//! Ores you saw: the ores open to air (a cave wall, a ravine, a lake bed) in the chunks around you,
//! never buried ones, kept per world and shown on the world map as small item icons, one per kind
//! per chunk. The map's right-click menu picks which kind shows.
//!
//! A client tick reads a few sections of the chunks within [`REACH`] chunks of you, nearest first,
//! each chunk once a session ([`client_tick`]); an ore counts when one of its six neighbours is air
//! or water. The world map's client part keeps the result in the world's map folder
//! ([`to_text`], [`load`]).
use crate::kit::sync::lock;
use crate::runtime::Dimension;
use mod_api::{BlockKey, ClientHost, Host};
#[allow(unused_imports)]
use mod_api::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

/// Chunks around you that are read, in chunks.
pub const REACH: i32 = 4;
/// Sections read per client tick (16 × 16 × 16 blocks each).
const SECTIONS_PER_TICK: usize = 3;
/// The lowest and highest section read (the overworld's full height covers the others').
const SECTION_MIN: i32 = -4;
const SECTION_MAX: i32 = 19;
/// The most ore spots kept per world.
const KEPT_MAX: usize = 50_000;

/// An ore's kind: its block id without the deepslate or nether variant (`minecraft:diamond_ore`).
pub fn kind_of(block: &str) -> Option<String> {
    if block == "minecraft:ancient_debris" {
        return Some(block.to_owned());
    }
    if !block.ends_with("_ore") {
        return None;
    }
    Some(block.replace("deepslate_", ""))
}

/// How rare a kind is, rarest 0: where icons would crowd, the rarest shows.
pub fn rarity(kind: &str) -> u8 {
    const ORDER: [&str; 10] = ["ancient_debris", "diamond", "emerald", "gold", "lapis", "redstone", "iron", "copper", "quartz", "coal"];
    ORDER.iter().position(|o| kind.contains(o)).map_or(u8::MAX, |i| i as u8)
}

/// One kind of ore seen in one chunk: where to draw it (the first spot seen) and how many.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub kind: String,
    pub at: [i32; 3],
    pub count: u32,
}

type ChunkKey = (Dimension, i32, i32);

#[derive(Default)]
struct Ores {
    /// The block keys of ores (to their kind) and of what counts as open (air, water).
    table: Option<(HashMap<BlockKey, String>, Vec<BlockKey>)>,
    /// Ores per chunk, as last read.
    chunks: BTreeMap<ChunkKey, Vec<Seen>>,
    /// Chunks read this session, and the one being read (its next section).
    read: BTreeSet<ChunkKey>,
    reading: Option<(ChunkKey, i32, Vec<Seen>)>,
    dirty: bool,
}

static ORES: Mutex<Option<Ores>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Ores) -> R) -> R {
    f(lock(&ORES).get_or_insert_with(Ores::default))
}

fn table(host: &dyn Host) -> (HashMap<BlockKey, String>, Vec<BlockKey>) {
    let mut ores = HashMap::new();
    let mut open = Vec::new();
    for key in host.block_keys() {
        let id = key.id(host);
        if let Some(kind) = kind_of(&id) {
            ores.insert(key, kind);
        } else if matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:water") {
            open.push(key);
        }
    }
    (ores, open)
}

/// The next chunk to read: the nearest within [`REACH`] not read this session.
fn next(read: &BTreeSet<ChunkKey>, dimension: Dimension, [cx, cz]: [i32; 2]) -> Option<ChunkKey> {
    let mut best: Option<(i32, ChunkKey)> = None;
    for dx in -REACH..=REACH {
        for dz in -REACH..=REACH {
            let key = (dimension, cx + dx, cz + dz);
            let d = dx * dx + dz * dz;
            if !read.contains(&key) && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, key));
            }
        }
    }
    best.map(|(_, key)| key)
}

/// Client tick: a few sections of the chunks around the player are read.
pub fn client_tick(host: &dyn ClientHost) {
    let read: &dyn Host = host;
    let Some(p) = host.local_player() else { return };
    let (Some(level), Some(at), Some(dim)) = (p.level(read), p.entity().block_position(read), p.dimension(read)) else { return };
    let dimension = Dimension::from_id(&dim.to_string());
    with(|o| {
        if o.table.is_none() {
            o.table = Some(table(read));
        }
        let (ores, open) = o.table.clone().unwrap_or_default();
        for _ in 0..SECTIONS_PER_TICK {
            if o.reading.as_ref().is_none_or(|(key, ..)| key.0 != dimension) {
                let Some(key) = next(&o.read, dimension, [at[0] >> 4, at[2] >> 4]) else { return };
                o.reading = Some((key, SECTION_MIN, Vec::new()));
            }
            let Some((key, section, found)) = o.reading.as_mut() else { return };
            let (_, cx, cz) = *key;
            let block = |pos: [i32; 3]| level.block(read, pos);
            for y in section.saturating_mul(16)..(*section + 1) * 16 {
                for x in cx * 16..cx * 16 + 16 {
                    for z in cz * 16..cz * 16 + 16 {
                        let Some(kind) = block([x, y, z]).and_then(|b| ores.get(&b)) else { continue };
                        let opened = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
                            .iter()
                            .any(|d| block([x + d[0], y + d[1], z + d[2]]).is_some_and(|n| open.contains(&n)));
                        if !opened {
                            continue;
                        }
                        match found.iter_mut().find(|s| &s.kind == kind) {
                            Some(s) => s.count += 1,
                            None => found.push(Seen { kind: kind.clone(), at: [x, y, z], count: 1 }),
                        }
                    }
                }
            }
            *section += 1;
            if *section > SECTION_MAX {
                let Some((key, _, found)) = o.reading.take() else { return };
                o.read.insert(key);
                let changed = o.chunks.get(&key).map_or(!found.is_empty(), |had| *had != found);
                if found.is_empty() {
                    o.chunks.remove(&key);
                } else if o.chunks.len() < KEPT_MAX || o.chunks.contains_key(&key) {
                    o.chunks.insert(key, found);
                }
                o.dirty |= changed;
            }
        }
    });
}


/// The ores seen in `dimension`: one per kind per chunk.
pub fn seen(dimension: Dimension) -> Vec<Seen> {
    with(|o| o.chunks.range((dimension, i32::MIN, i32::MIN)..=(dimension, i32::MAX, i32::MAX)).flat_map(|(_, s)| s.iter().cloned()).collect())
}

/// The kinds seen anywhere, sorted.
pub fn kinds() -> Vec<String> {
    with(|o| o.chunks.values().flatten().map(|s| s.kind.clone()).collect::<BTreeSet<_>>().into_iter().collect())
}

/// What to keep when something changed since the last time: a line per kind per chunk,
/// `<dimension>\t<x>\t<y>\t<z>\t<kind>\t<count>`.
pub fn to_text() -> Option<String> {
    with(|o| {
        if !o.dirty {
            return None;
        }
        o.dirty = false;
        let mut out = String::new();
        for ((d, ..), seen) in &o.chunks {
            for s in seen {
                out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", d.id(), s.at[0], s.at[1], s.at[2], s.kind, s.count));
            }
        }
        Some(out)
    })
}

/// A world's kept ores (a new world: empty text); what this session read starts over.
pub fn load(text: &str) {
    with(|o| {
        o.chunks.clear();
        o.read.clear();
        o.reading = None;
        o.dirty = false;
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let [d, x, y, z, kind, count] = f[..] else { continue };
            let (Ok(x), Ok(y), Ok(z), Ok(count)) = (x.parse::<i32>(), y.parse::<i32>(), z.parse::<i32>(), count.parse::<u32>()) else { continue };
            if kind_of(kind).is_none() {
                continue;
            }
            let key = (Dimension::from_id(d), x >> 4, z >> 4);
            if o.chunks.len() >= KEPT_MAX && !o.chunks.contains_key(&key) {
                continue;
            }
            o.chunks.entry(key).or_default().push(Seen { kind: kind.to_owned(), at: [x, y, z], count });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_is_the_ore_without_its_variant() {
        assert_eq!(kind_of("minecraft:deepslate_diamond_ore").as_deref(), Some("minecraft:diamond_ore"));
        assert_eq!(kind_of("minecraft:nether_gold_ore").as_deref(), Some("minecraft:nether_gold_ore"));
        assert_eq!(kind_of("minecraft:ancient_debris").as_deref(), Some("minecraft:ancient_debris"));
        assert_eq!(kind_of("minecraft:stone"), None);
    }

    #[test]
    fn the_rarest_comes_first() {
        assert!(rarity("minecraft:diamond_ore") < rarity("minecraft:iron_ore"));
        assert!(rarity("minecraft:ancient_debris") < rarity("minecraft:diamond_ore"));
        assert_eq!(rarity("minecraft:nether_gold_ore"), rarity("minecraft:gold_ore"));
        assert!(rarity("minecraft:coal_ore") < rarity("mod:strange_ore"));
    }

    #[test]
    fn the_nearest_unread_chunk_comes_first() {
        let mut read = BTreeSet::new();
        assert_eq!(next(&read, Dimension::Overworld, [3, -2]), Some((Dimension::Overworld, 3, -2)));
        read.insert((Dimension::Overworld, 3, -2));
        let (_, x, z) = next(&read, Dimension::Overworld, [3, -2]).unwrap();
        assert_eq!((x - 3).abs() + (z + 2).abs(), 1);
    }

    #[test]
    fn kept_ores_come_back() {
        load("minecraft:overworld\t17\t-40\t3\tminecraft:diamond_ore\t4\nminecraft:the_nether\t1\t20\t1\tminecraft:ancient_debris\t1\nbad line\n");
        assert_eq!(seen(Dimension::Overworld), vec![Seen { kind: "minecraft:diamond_ore".into(), at: [17, -40, 3], count: 4 }]);
        assert_eq!(kinds(), vec!["minecraft:ancient_debris".to_owned(), "minecraft:diamond_ore".to_owned()]);
        assert_eq!(to_text(), None, "nothing new to keep");
        load("");
        assert!(kinds().is_empty());
    }
}
