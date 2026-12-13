//! Fallback: build the placement index from the text spoiler log when the multidata cannot be read.
//!
//! Weaker than multidata: the log has no item flags, so only items listed in its Playthrough
//! section are marked progression. Lines look like `Location Name (Finder): Item Name (Receiver)`.

use crate::datapackage::DataPackageStore;
use crate::placements::{Placement, PlacementIndex};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct SlotRef {
    pub slot: u32,
    pub name: String,
    pub game: String,
}

struct Line<'a> {
    location: &'a str,
    finder: &'a SlotRef,
    item: &'a str,
    receiver: &'a SlotRef,
}

/// Split one spoiler line. Names may contain colons and parentheses, so match the known slot
/// names instead of splitting on punctuation.
fn parse_line<'a>(line: &'a str, slots: &'a [SlotRef]) -> Option<Line<'a>> {
    let line = line.trim_end();
    // Receiver: the longest slot name that closes the line.
    let receiver = slots
        .iter()
        .filter(|s| line.ends_with(&format!(" ({})", s.name)))
        .max_by_key(|s| s.name.len())?;
    let body = &line[..line.len() - receiver.name.len() - 3];
    // Finder: the leftmost ` (Name): ` marker.
    let mut best: Option<(usize, &SlotRef, usize)> = None;
    for s in slots {
        let marker = format!(" ({}): ", s.name);
        if let Some(pos) = body.find(&marker)
            && best.is_none_or(|(p, _, _)| pos < p)
        {
            best = Some((pos, s, marker.len()));
        }
    }
    let (pos, finder, marker_len) = best?;
    Some(Line { location: &body[..pos], finder, item: &body[pos + marker_len..], receiver })
}

/// Lines of the block that follows `header` (a line that is exactly `header`), up to a blank line.
/// The Playthrough section has several blocks (`0: {` ... `}`), so it is read by `section_lines_until`.
fn section_lines<'a>(text: &'a str, header: &str) -> Vec<&'a str> {
    let mut lines = text.lines().skip_while(|l| l.trim() != header).skip(1).skip_while(|l| l.trim().is_empty());
    let mut out = Vec::new();
    for l in lines.by_ref() {
        if l.trim().is_empty() {
            break;
        }
        out.push(l);
    }
    out
}

/// Everything after `header` until the end of the text (the Playthrough runs to the next section).
fn section_lines_to_end<'a>(text: &'a str, header: &str) -> Vec<&'a str> {
    text.lines().skip_while(|l| l.trim() != header).skip(1).collect()
}

/// The Playthrough blocks (`0: {` ... `}`) as spheres. Unlike the multidata spheres these hold only the
/// locations that matter for beating the game, which is enough to say what to do next.
fn playthrough_spheres(text: &str, store: &DataPackageStore, slots: &[SlotRef]) -> Vec<Vec<(u32, i64)>> {
    let mut spheres: Vec<Vec<(u32, i64)>> = Vec::new();
    for l in section_lines_to_end(text, "Playthrough:") {
        let t = l.trim();
        if t.ends_with(": {") && t[..t.len() - 3].chars().all(|c| c.is_ascii_digit()) && t.len() > 3 {
            spheres.push(Vec::new());
        } else if let (Some(p), Some(sphere)) = (parse_line(t, slots), spheres.last_mut())
            && let Some(id) = store.location_id(&p.finder.game, p.location)
        {
            sphere.push((p.finder.slot, id));
        }
    }
    spheres.retain(|s| !s.is_empty());
    spheres
}

pub fn index_from_spoiler(text: &str, seed_name: &str, store: &DataPackageStore, slots: &[SlotRef]) -> Result<PlacementIndex, String> {
    let location_lines = section_lines(text, "Locations:");
    if location_lines.is_empty() {
        return Err("This seed has no spoiler log and its data file could not be read.".into());
    }

    // Playthrough entries are the items known to matter for logic: mark them progression.
    let mut playthrough: HashMap<(u32, String), ()> = HashMap::new();
    for l in section_lines_to_end(text, "Playthrough:") {
        if let Some(p) = parse_line(l.trim(), slots) {
            playthrough.insert((p.finder.slot, p.location.to_string()), ());
        }
    }

    let mut placements = Vec::new();
    for l in location_lines {
        let Some(p) = parse_line(l, slots) else { continue };
        // Events have no id in the data package: skip them.
        let (Some(location_id), Some(item_id)) = (store.location_id(&p.finder.game, p.location), store.item_id(&p.receiver.game, p.item)) else {
            continue;
        };
        let flags = if playthrough.contains_key(&(p.finder.slot, p.location.to_string())) { 1 } else { 0 };
        placements.push(Placement { finding_slot: p.finder.slot, location_id, receiving_slot: p.receiver.slot, item_id, flags });
    }
    if placements.is_empty() {
        return Err("The spoiler log has no placements this site can read.".into());
    }
    Ok(PlacementIndex::from_placements(seed_name, placements).with_spheres(playthrough_spheres(text, store, slots)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots() -> Vec<SlotRef> {
        vec![
            SlotRef { slot: 1, name: "Alex".into(), game: "G".into() },
            SlotRef { slot: 2, name: "Alex (alt)".into(), game: "G".into() },
        ]
    }

    #[test]
    fn splits_lines_with_awkward_names() {
        let s = slots();
        let l = parse_line("Chest: West (Hidden) (Alex): Key (Alex (alt))", &s).unwrap();
        assert_eq!(l.location, "Chest: West (Hidden)");
        assert_eq!(l.finder.slot, 1);
        assert_eq!(l.item, "Key");
        assert_eq!(l.receiver.slot, 2);
    }

    #[test]
    fn ignores_lines_that_are_not_placements() {
        assert!(parse_line("Players: 4", &slots()).is_none());
    }

    #[test]
    fn missing_locations_section_is_a_clear_error() {
        let store = DataPackageStore::new();
        let err = index_from_spoiler("no spoiler here", "seed", &store, &slots()).unwrap_err();
        assert!(err.contains("no spoiler log"));
    }
}
