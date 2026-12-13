//! Read the placements out of an Archipelago multidata file.
//!
//! Format (verified against Archipelago 0.6.x output): byte 0 is a format version (3),
//! bytes 1.. are a zlib stream holding a Python pickle of a dict. We need two keys:
//! `seed_name` (str) and `locations`: `{finding_slot: {location_id: (item_id, receiving_slot, flags)}}`.
//! The pickle also holds Archipelago's own classes (`NetworkSlot` and friends); unresolvable
//! globals are replaced with `None`, so they never matter.

use crate::placements::{Placement, PlacementIndex};
use flate2::read::ZlibDecoder;
use serde_pickle::{DeOptions, HashableValue, Value};
use std::io::Read;

pub struct MultiData {
    pub seed_name: String,
    pub placements: Vec<Placement>,
    /// `spheres`: `[{slot: {location_id, ...}}, ...]`, empty when the seed has none.
    pub spheres: Vec<Vec<(u32, i64)>>,
}

fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::I64(n) => Some(*n),
        Value::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

fn key_i64(k: &HashableValue) -> Option<i64> {
    match k {
        HashableValue::I64(n) => Some(*n),
        _ => None,
    }
}

fn dict_get<'a>(dict: &'a std::collections::BTreeMap<HashableValue, Value>, key: &str) -> Option<&'a Value> {
    dict.get(&HashableValue::String(key.to_string()))
}

pub fn parse(bytes: &[u8]) -> Result<MultiData, String> {
    let (version, body) = bytes.split_first().ok_or("multidata file is empty")?;
    if *version == 0 || *version > 10 {
        return Err(format!("unexpected multidata format version {version}"));
    }
    let mut raw = Vec::new();
    ZlibDecoder::new(body).read_to_end(&mut raw).map_err(|e| format!("multidata is not a valid zlib stream: {e}"))?;
    let value = serde_pickle::value_from_slice(&raw, DeOptions::new().replace_unresolved_globals())
        .map_err(|e| format!("cannot read multidata pickle: {e}"))?;

    let Value::Dict(root) = value else { return Err("multidata root is not a dict".into()) };
    let seed_name = match dict_get(&root, "seed_name") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("multidata has no seed_name".into()),
    };
    let Some(Value::Dict(locations)) = dict_get(&root, "locations") else { return Err("multidata has no locations".into()) };

    let mut placements = Vec::new();
    for (slot_key, per_slot) in locations {
        let finding = key_i64(slot_key).ok_or("location table has a non-integer slot")?;
        let Value::Dict(per_slot) = per_slot else { return Err("location table entry is not a dict".into()) };
        for (loc_key, entry) in per_slot {
            let location_id = key_i64(loc_key).ok_or("location table has a non-integer location id")?;
            let Value::Tuple(parts) = entry else { return Err("placement is not a tuple".into()) };
            let (Some(item), Some(receiver), flags) = (
                parts.first().and_then(as_i64),
                parts.get(1).and_then(as_i64),
                parts.get(2).and_then(as_i64).unwrap_or(0),
            ) else {
                return Err("placement tuple has the wrong shape".into());
            };
            // Negative location ids are server-side events; they hold no real item.
            if location_id < 0 || item < 0 {
                continue;
            }
            placements.push(Placement {
                finding_slot: finding as u32,
                location_id,
                receiving_slot: receiver as u32,
                item_id: item,
                flags: flags as u32,
            });
        }
    }
    placements.sort_by_key(|p| (p.finding_slot, p.location_id));

    let mut spheres = Vec::new();
    if let Some(Value::List(list)) = dict_get(&root, "spheres") {
        for sphere in list {
            let Value::Dict(per_slot) = sphere else { continue };
            let mut entries = Vec::new();
            for (slot_key, locs) in per_slot {
                let Some(slot) = key_i64(slot_key) else { continue };
                let ids: Vec<&HashableValue> = match locs {
                    Value::Set(s) | Value::FrozenSet(s) => s.iter().collect(),
                    Value::List(_) | Value::Tuple(_) => Vec::new(), // not written by Archipelago; ignored
                    _ => Vec::new(),
                };
                for id in ids {
                    if let Some(l) = key_i64(id).filter(|l| *l >= 0) {
                        entries.push((slot as u32, l));
                    }
                }
            }
            entries.sort_unstable();
            spheres.push(entries);
        }
    }
    Ok(MultiData { seed_name, placements, spheres })
}

/// Zip bytes straight to an index. Falls back to nothing: callers decide whether to try the spoiler.
pub fn index_from_zip(bytes: &[u8]) -> Result<PlacementIndex, String> {
    let contents = crate::zipfile::read_zip(bytes)?;
    let data = contents.multidata.ok_or("the zip has no .archipelago file")?;
    let md = parse(&data)?;
    Ok(PlacementIndex::from_placements(&md.seed_name, md.placements).with_spheres(md.spheres))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_garbage() {
        assert!(parse(&[]).is_err());
        assert!(parse(&[3, 1, 2, 3, 4]).is_err());
        assert!(parse(&[0, 1, 2]).is_err());
    }
}
