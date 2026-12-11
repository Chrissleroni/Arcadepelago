//! Open an `AP_*.zip` produced by local generation and pull out the two files we care about.

use std::io::{Cursor, Read};

#[derive(Debug, Default)]
pub struct ZipContents {
    /// The `.archipelago` multidata file (zlib-compressed pickle).
    pub multidata: Option<Vec<u8>>,
    /// The spoiler log text, if the seed was generated with one.
    pub spoiler: Option<String>,
}

pub fn read_zip(bytes: &[u8]) -> Result<ZipContents, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("not a zip file: {e}"))?;
    let mut out = ZipContents::default();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| format!("cannot read zip entry: {e}"))?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().map(|n| n.to_string()).unwrap_or_default();
        let lower = name.to_lowercase();
        if lower.ends_with(".archipelago") && out.multidata.is_none() {
            let mut buf = Vec::with_capacity(file.size() as usize);
            file.read_to_end(&mut buf).map_err(|e| format!("cannot read {name}: {e}"))?;
            out.multidata = Some(buf);
        } else if lower.ends_with("_spoiler.txt") && out.spoiler.is_none() {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).map_err(|e| format!("cannot read {name}: {e}"))?;
            // The spoiler starts with a byte order mark; drop it.
            let text = String::from_utf8_lossy(&buf).trim_start_matches('\u{feff}').to_string();
            out.spoiler = Some(text);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_zip() {
        assert!(read_zip(b"definitely not a zip").is_err());
    }
}
