use std::{collections::HashSet, fs::File, io::Read, path::Path};

/// Read only the summary index of Steam's version 42 appinfo shards.
/// Unknown formats and malformed entries leave the app visible.
fn collect_index(bytes: &[u8], tools: &mut HashSet<String>) {
    fn word(bytes: &[u8], offset: usize) -> Option<u32> {
        Some(u32::from_le_bytes(
            bytes.get(offset..offset + 4)?.try_into().ok()?,
        ))
    }
    fn parse(bytes: &[u8]) -> Option<Vec<String>> {
        if word(bytes, 0)? != 0x0756442a {
            return None;
        }
        let count = word(bytes, 16)? as usize;
        let index_size = word(bytes, 20)? as usize;
        let end = 44usize.checked_add(index_size)?;
        let bytes = bytes.get(..end)?;
        let mut pos = 44usize;
        let mut result = Vec::new();
        for _ in 0..count {
            let id = word(bytes, pos)?;
            let summary = word(bytes, pos + 12)? as usize;
            if summary < 41 {
                return None;
            }
            let next = pos.checked_add(16)?.checked_add(summary)?;
            if next > end {
                return None;
            }
            // Type follows the 20-byte SHA-1 in the summary.
            if word(bytes, pos + 53)? == 4 {
                result.push(id.to_string());
            }
            pos = next;
        }
        Some(result)
    }
    if let Some(ids) = parse(bytes) {
        tools.extend(ids);
    }
}

pub fn installed_tools() -> HashSet<String> {
    let mut tools = HashSet::new();
    for root in super::steam::platform_roots() {
        let dir = root.join("appcache/appinfo");
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_shard(&path) {
                continue;
            }
            let Ok(mut file) = File::open(path) else {
                continue;
            };
            let mut header = [0u8; 44];
            if file.read_exact(&mut header).is_err() || header[..4] != 0x0756442au32.to_le_bytes() {
                continue;
            }
            let size = u32::from_le_bytes(header[20..24].try_into().unwrap()) as usize;
            if size > 16 * 1024 * 1024 {
                continue;
            }
            let mut bytes = header.to_vec();
            if file.take(size as u64).read_to_end(&mut bytes).is_ok() && bytes.len() == 44 + size {
                collect_index(&bytes, &mut tools);
            }
        }
    }
    tools
}

fn is_shard(path: &Path) -> bool {
    path.file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("appinfo_"))
        .and_then(|s| s.strip_suffix(".vdf"))
        .is_some_and(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_tools_are_hidden() {
        let mut bytes = vec![0u8; 44 + 2 * 57];
        bytes[..4].copy_from_slice(&0x0756442au32.to_le_bytes());
        bytes[16..20].copy_from_slice(&2u32.to_le_bytes());
        bytes[20..24].copy_from_slice(&114u32.to_le_bytes());
        for (pos, id, kind) in [(44, 12u32, 4u32), (101, 13, 1)] {
            bytes[pos..pos + 4].copy_from_slice(&id.to_le_bytes());
            bytes[pos + 12..pos + 16].copy_from_slice(&41u32.to_le_bytes());
            bytes[pos + 53..pos + 57].copy_from_slice(&kind.to_le_bytes());
        }
        let mut tools = HashSet::new();
        collect_index(&bytes, &mut tools);
        assert!(tools.contains("12"));
        assert!(!tools.contains("13"));
        collect_index(&bytes[..50], &mut tools);
        assert_eq!(tools.len(), 1);
    }
}
