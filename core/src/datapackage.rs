//! DataPackage store: item and location names for every game in the room.
//! Ids are unique only within one game, so every lookup takes the game name.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default, Clone)]
struct GameData {
    checksum: String,
    item_name_to_id: HashMap<String, i64>,
    location_name_to_id: HashMap<String, i64>,
    item_id_to_name: HashMap<i64, String>,
    location_id_to_name: HashMap<i64, String>,
}

#[derive(Debug, Default, Clone)]
pub struct DataPackageStore {
    games: HashMap<String, GameData>,
}

fn read_name_map(value: &Value, key: &str) -> Result<HashMap<String, i64>, String> {
    let obj = value
        .get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| format!("data package is missing `{key}`"))?;
    let mut out = HashMap::with_capacity(obj.len());
    for (name, id) in obj {
        let id = id.as_i64().ok_or_else(|| format!("`{key}` has a non-integer id for {name}"))?;
        out.insert(name.clone(), id);
    }
    Ok(out)
}

impl DataPackageStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Games from `games` that this store lacks, or holds with a different checksum.
    pub fn missing_games(&self, games: &[String], checksums: &HashMap<String, String>) -> Vec<String> {
        games
            .iter()
            .filter(|g| match (self.games.get(*g), checksums.get(*g)) {
                (None, _) => true,
                (Some(have), Some(want)) => &have.checksum != want,
                (Some(_), None) => false,
            })
            .cloned()
            .collect()
    }

    pub fn add_game(&mut self, game: &str, checksum: &str, data: &Value) -> Result<(), String> {
        let item_name_to_id = read_name_map(data, "item_name_to_id")?;
        let location_name_to_id = read_name_map(data, "location_name_to_id")?;
        let item_id_to_name = item_name_to_id.iter().map(|(n, i)| (*i, n.clone())).collect();
        let location_id_to_name = location_name_to_id.iter().map(|(n, i)| (*i, n.clone())).collect();
        self.games.insert(
            game.to_string(),
            GameData { checksum: checksum.to_string(), item_name_to_id, location_name_to_id, item_id_to_name, location_id_to_name },
        );
        Ok(())
    }

    pub fn has_game(&self, game: &str) -> bool {
        self.games.contains_key(game)
    }

    pub fn item_name(&self, game: &str, id: i64) -> Option<&str> {
        self.games.get(game)?.item_id_to_name.get(&id).map(String::as_str)
    }

    pub fn location_name(&self, game: &str, id: i64) -> Option<&str> {
        self.games.get(game)?.location_id_to_name.get(&id).map(String::as_str)
    }

    pub fn item_id(&self, game: &str, name: &str) -> Option<i64> {
        self.games.get(game)?.item_name_to_id.get(name).copied()
    }

    pub fn location_id(&self, game: &str, name: &str) -> Option<i64> {
        self.games.get(game)?.location_name_to_id.get(name).copied()
    }

    pub fn search_items(&self, game: &str, query: &str, allowed: Option<&HashSet<i64>>, limit: usize) -> Vec<(i64, String)> {
        match self.games.get(game) {
            Some(g) => search(&g.item_name_to_id, query, allowed, limit),
            None => Vec::new(),
        }
    }

    pub fn search_locations(&self, game: &str, query: &str, allowed: Option<&HashSet<i64>>, limit: usize) -> Vec<(i64, String)> {
        match self.games.get(game) {
            Some(g) => search(&g.location_name_to_id, query, allowed, limit),
            None => Vec::new(),
        }
    }
}

/// Case-insensitive substring search, results sorted by name. Empty query matches everything.
fn search(map: &HashMap<String, i64>, query: &str, allowed: Option<&HashSet<i64>>, limit: usize) -> Vec<(i64, String)> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(i64, String)> = map
        .iter()
        .filter(|(name, id)| allowed.is_none_or(|a| a.contains(*id)) && (q.is_empty() || name.to_lowercase().contains(&q)))
        .map(|(name, id)| (*id, name.clone()))
        .collect();
    hits.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> DataPackageStore {
        let mut s = DataPackageStore::new();
        s.add_game(
            "G",
            "abc",
            &json!({"item_name_to_id": {"Hookshot": 1, "Boomerang": 2, "Hammer": 3},
                    "location_name_to_id": {"Clock Tower Chest": 10, "Lake Chest": 11}}),
        )
        .unwrap();
        s
    }

    #[test]
    fn lookups_by_game_and_id() {
        let s = sample();
        assert_eq!(s.item_name("G", 2), Some("Boomerang"));
        assert_eq!(s.location_name("G", 11), Some("Lake Chest"));
        assert_eq!(s.item_name("Other", 2), None);
        assert_eq!(s.item_id("G", "Hammer"), Some(3));
    }

    #[test]
    fn search_is_case_insensitive_sorted_and_limited() {
        let s = sample();
        let hits = s.search_items("G", "HO", None, 10);
        assert_eq!(hits, vec![(1, "Hookshot".to_string())]);
        let all = s.search_items("G", "", None, 2);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].1, "Boomerang");
    }

    #[test]
    fn search_respects_allowed_ids() {
        let s = sample();
        let allowed: HashSet<i64> = [3].into_iter().collect();
        let hits = s.search_items("G", "", Some(&allowed), 10);
        assert_eq!(hits, vec![(3, "Hammer".to_string())]);
    }

    #[test]
    fn missing_games_checks_checksums() {
        let s = sample();
        let games = vec!["G".to_string(), "H".to_string()];
        let mut sums = HashMap::new();
        sums.insert("G".to_string(), "abc".to_string());
        sums.insert("H".to_string(), "zzz".to_string());
        assert_eq!(s.missing_games(&games, &sums), vec!["H".to_string()]);
        sums.insert("G".to_string(), "changed".to_string());
        assert_eq!(s.missing_games(&games, &sums), vec!["G".to_string(), "H".to_string()]);
    }

    #[test]
    fn bad_data_is_an_error() {
        let mut s = DataPackageStore::new();
        assert!(s.add_game("G", "x", &json!({"item_name_to_id": {}})).is_err());
    }
}
