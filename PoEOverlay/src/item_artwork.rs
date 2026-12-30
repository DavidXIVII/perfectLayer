use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) struct ItemArtwork {
    directory: PathBuf,
    legacy_directory: Option<PathBuf>,
    icons: HashMap<String, String>,
}

impl ItemArtwork {
    pub(crate) fn open(snapshot: &Path) -> Self {
        let cache = snapshot.parent().unwrap_or_else(|| Path::new("."));
        let directory = cache.join("item-artwork");
        let (map, legacy_directory) =
            match std::fs::read_to_string(directory.join("item-icon-map.tsv")) {
                Ok(map) => (map, None),
                Err(_) => (
                    std::fs::read_to_string(snapshot.with_extension("altar-icon-map"))
                        .unwrap_or_default(),
                    Some(cache.join("altar-artwork")),
                ),
            };
        let icons = map
            .lines()
            .filter_map(|line| {
                let (id, file) = line.split_once('\t')?;
                Some((id.to_owned(), file.to_owned()))
            })
            .collect();
        Self {
            directory,
            legacy_directory,
            icons,
        }
    }

    pub(crate) fn thumbnail(&self, item_id: &str) -> Option<Vec<u32>> {
        let filename = self.icons.get(item_id)?;
        self.legacy_directory
            .as_deref()
            .and_then(|directory| clean_icon(directory, filename))
            .or_else(|| clean_icon(&self.directory, filename))
    }
}

fn clean_icon(directory: &std::path::Path, filename: &str) -> Option<Vec<u32>> {
    let key = filename.strip_suffix(".bgra")?;
    if key.len() != 64 || !key.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = std::fs::read(directory.join(filename)).ok()?;
    if !matches!(bytes.len(), 4096 | 16384) {
        return None;
    }
    let (pixels, _) = bytes.as_chunks::<4>();
    Some(pixels.iter().copied().map(u32::from_le_bytes).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_legacy_index_can_use_shared_thumbnails_after_deduplication() {
        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let cache =
            std::env::temp_dir().join(format!("poe-artwork-{}-{suffix}", std::process::id()));
        let legacy = cache.join("altar-artwork");
        let shared = cache.join("item-artwork");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&shared).unwrap();
        let filename = format!("{}.bgra", "a".repeat(64));
        let snapshot = cache.join("poe-overlay.tsv");
        fs::write(
            snapshot.with_extension("altar-icon-map"),
            format!("redbeak\t{filename}\n"),
        )
        .unwrap();
        fs::write(legacy.join(&filename), [1; 4096]).unwrap();
        fs::write(shared.join(&filename), [2; 4096]).unwrap();

        let artwork = ItemArtwork::open(&snapshot);
        let distinct_legacy = artwork.thumbnail("redbeak");
        fs::remove_file(legacy.join(&filename)).unwrap();
        let shared_copy = artwork.thumbnail("redbeak");
        fs::remove_dir_all(cache).unwrap();

        assert_eq!(distinct_legacy.unwrap()[0], 0x01010101);
        assert_eq!(shared_copy.unwrap()[0], 0x02020202);
    }
}
