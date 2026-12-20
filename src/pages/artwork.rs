use crate::discovery::{cache, model::*, reconcile::Library};
use eframe::egui;
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

type ResultImage = (GameId, u64, Option<egui::ColorImage>);

#[derive(Default)]
pub struct Artwork {
    sender: Option<mpsc::Sender<Request>>,
    receiver: Option<mpsc::Receiver<ResultImage>>,
    textures: HashMap<GameId, Option<egui::TextureHandle>>,
    generations: HashMap<GameId, u64>,
    roots: Option<Vec<PathBuf>>,
}

struct Request {
    id: GameId,
    generation: u64,
    paths: Vec<PathBuf>,
    steam: Option<String>,
    epic: Option<(String, String)>,
}

impl Artwork {
    pub fn invalidate(&mut self, id: &GameId) {
        self.textures.remove(id);
        *self.generations.entry(id.clone()).or_default() += 1;
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.receiver {
            while let Ok((id, generation, image)) = rx.try_recv() {
                if self.generations.get(&id).copied().unwrap_or(0) != generation {
                    continue;
                }
                let texture = image.map(|img| {
                    ctx.load_texture(format!("cover:{}", id.0), img, egui::TextureOptions::LINEAR)
                });
                self.textures.insert(id, texture);
            }
        }
    }

    pub fn cover(
        &mut self,
        ctx: &egui::Context,
        library: &Library,
        game: &Game,
    ) -> Option<egui::TextureHandle> {
        if let Some(texture) = self.textures.get(&game.id) {
            return texture.clone();
        }
        if self.sender.is_none() {
            let (tx, rx) = mpsc::channel::<Request>();
            let (out, results) = mpsc::channel();
            let ctx = ctx.clone();
            if std::thread::Builder::new()
                .name("artwork".into())
                .spawn(move || {
                    while let Ok(request) = rx.recv() {
                        let image = resolve(&request).0;
                        if out.send((request.id, request.generation, image)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                })
                .is_ok()
            {
                self.sender = Some(tx);
                self.receiver = Some(results);
            }
        }
        if let Some(tx) = &self.sender {
            let roots = self
                .roots
                .get_or_insert_with(crate::discovery::steam::platform_roots);
            let mut request = request(library, game, roots);
            request.generation = self.generations.get(&game.id).copied().unwrap_or(0);
            if tx.send(request).is_ok() {
                self.textures.insert(game.id.clone(), None);
            }
        }
        None
    }
}

fn request(library: &Library, game: &Game, roots: &[PathBuf]) -> Request {
    let mut paths: Vec<PathBuf> = game.artwork.iter().cloned().collect();
    let mut steam = None;
    let mut epic = None;
    for installation in library
        .installations
        .values()
        .filter(|i| i.game_id == game.id)
    {
        for target in &installation.targets {
            if let LaunchTarget::Epic(id) = target {
                if !id.is_empty() && id.len() <= 256 {
                    epic = Some((
                        id.clone(),
                        library
                            .records
                            .values()
                            .find(|r| r.game_id == game.id && r.key.source == SourceKind::Epic)
                            .map(|r| r.reported_title.clone())
                            .unwrap_or_else(|| game.title.clone()),
                    ));
                }
            }
            let LaunchTarget::Steam(id) = target else {
                continue;
            };
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            steam = Some(id.clone());
            for root in roots {
                let dir = root.join("appcache/librarycache");
                paths.push(dir.join(format!("{id}_library_600x900.jpg")));
                paths.push(dir.join(id).join("library_600x900.jpg"));
                paths.push(dir.join(id).join("header.jpg"));
                paths.push(dir.join(format!("{id}_header.jpg")));
            }
        }
    }
    Request {
        id: game.id.clone(),
        generation: 0,
        paths,
        steam,
        epic,
    }
}

fn resolve(request: &Request) -> (Option<egui::ColorImage>, String) {
    for path in &request.paths {
        if let Some(image) = decode(path) {
            return (Some(image), format!("local {}", path.display()));
        }
        if path.file_name().is_some_and(|n| n == "library_600x900.jpg") {
            if let Some(dir) = path.parent() {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    let entries: Vec<_> = entries.flatten().take(128).collect();
                    for name in ["library_600x900.jpg", "library_capsule.jpg"] {
                        for entry in &entries {
                            let nested = entry.path().join(name);
                            if let Some(image) = decode(&nested) {
                                if let Some(id) = &request.steam {
                                    let destination = cache::path().and_then(|p| {
                                        p.parent().map(|p| {
                                            p.join("artwork").join(format!("steam-{id}.jpg"))
                                        })
                                    });
                                    if let Some(destination) = destination {
                                        if let Some(parent) = destination.parent() {
                                            if std::fs::create_dir_all(parent).is_ok() {
                                                let temp = destination.with_extension("tmp");
                                                if std::fs::copy(&nested, &temp).is_ok() {
                                                    let _ = std::fs::rename(temp, destination);
                                                }
                                            }
                                        }
                                    }
                                }
                                return (Some(image), format!("local {}", nested.display()));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(id) = &request.steam {
        let cached = cache::path().and_then(|p| {
            p.parent()
                .map(|p| p.join("artwork").join(format!("steam-{id}.jpg")))
        });
        if let Some(path) = &cached {
            if let Some(image) = decode(path) {
                return (Some(image), format!("cache {}", path.display()));
            }
        }
        for name in ["library_600x900.jpg", "header.jpg"] {
            let url = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/{name}");
            let Ok(response) = ureq::get(&url).timeout(Duration::from_secs(12)).call() else {
                continue;
            };
            let mut bytes = Vec::new();
            if response
                .into_reader()
                .take(16 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .is_err()
                || bytes.len() > 16 * 1024 * 1024
            {
                continue;
            }
            let Some(image) = decode_bytes(&bytes) else {
                continue;
            };
            if let Some(path) = &cached {
                if let Some(parent) = path.parent() {
                    if std::fs::create_dir_all(parent).is_ok() {
                        let temp = path.with_extension("tmp");
                        if std::fs::write(&temp, &bytes).is_ok() {
                            let _ = std::fs::rename(temp, path);
                        }
                    }
                }
            }
            return (Some(image), url);
        }
    }
    if let Some((id, title)) = &request.epic {
        let cache_path = cache::path().and_then(|p| {
            let key: String = id.bytes().map(|b| format!("{b:02x}")).collect();
            p.parent()
                .map(|p| p.join("artwork").join(format!("epic-{key}.img")))
        });
        if let Some(path) = &cache_path {
            if let Some(image) = decode(path) {
                return (Some(image), format!("cache {}", path.display()));
            }
        }
        if let Some(url) = epic_product_artwork(title) {
            if let Some((bytes, image)) = download_image(&url) {
                if let Some(path) = cache_path {
                    if let Some(parent) = path.parent() {
                        if std::fs::create_dir_all(parent).is_ok() {
                            let temp = path.with_extension("tmp");
                            if std::fs::write(&temp, bytes).is_ok() {
                                let _ = std::fs::rename(temp, path);
                            }
                        }
                    }
                }
                return (Some(image), url);
            }
        }
    }
    (None, "No matching artwork available".into())
}

fn product_slug(title: &str) -> Option<String> {
    if title.len() > 120 {
        return None;
    }
    let slug = title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        None
    } else {
        Some(slug)
    }
}

fn epic_product_artwork(title: &str) -> Option<String> {
    let slug = product_slug(title)?;
    let url = format!("https://store-content.ak.epicgames.com/api/en-US/content/products/{slug}");
    let response = ureq::get(&url)
        .timeout(Duration::from_secs(12))
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    let product: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    product_image(&product, title)
}

fn product_image(product: &serde_json::Value, title: &str) -> Option<String> {
    // Require an exact product-name match. Search results and edition names
    // are not sufficient evidence that the image belongs to the installed game.
    if !product
        .get("productName")?
        .as_str()?
        .trim()
        .eq_ignore_ascii_case(title.trim())
    {
        return None;
    }
    let pages = product.get("pages")?.as_array()?;
    for page in pages {
        if !page
            .get("productName")
            .and_then(|v| v.as_str())
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(title.trim()))
        {
            continue;
        }
        let hero = page.get("data")?.get("hero")?;
        for field in ["portraitBackgroundImageUrl", "backgroundImageUrl"] {
            if let Some(url) = hero.get(field).and_then(|v| v.as_str()) {
                if url.starts_with("https://cdn2.unrealengine.com/")
                    || url.starts_with("https://cdn1.epicgames.com/")
                    || url.starts_with("https://cdn.epicgames.com/")
                {
                    return Some(url.into());
                }
            }
        }
    }
    None
}

fn download_image(url: &str) -> Option<(Vec<u8>, egui::ColorImage)> {
    let response = ureq::get(url)
        .timeout(Duration::from_secs(15))
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    let image = decode_bytes(&bytes)?;
    Some((bytes, image))
}
pub(super) fn decode(path: &Path) -> Option<egui::ColorImage> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    decode_bytes(&bytes)
}

fn decode_bytes(bytes: &[u8]) -> Option<egui::ColorImage> {
    if bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(380, 570).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}

/// Diagnose the card resolver; may populate the artwork cache.
pub fn diagnose(library: &Library) {
    let roots = crate::discovery::steam::platform_roots();
    println!("Steam roots: {:?}", roots);
    for game in library.games.values() {
        let req = request(library, game, &roots);

        let (image, source) = resolve(&req);
        println!(
            "{} | {} | {}",
            game.title,
            if image.is_some() { "loaded" } else { "missing" },
            source
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_images_are_rejected() {
        assert!(decode_bytes(b"not an image").is_none());
    }
}

#[cfg(test)]
mod epic_artwork_tests {
    use super::*;
    #[test]
    fn requires_exact_product_and_epic_image_host() {
        let product = serde_json::json!({
            "productName": "Example",
            "pages": [{"productName": "Example", "data": {"hero": {
                "portraitBackgroundImageUrl": "https://cdn2.unrealengine.com/cover.jpg"
            }}}]
        });
        assert!(product_image(&product, "Example").is_some());
        assert!(product_image(&product, "Other").is_none());
        let mut invalid = product;
        invalid["pages"][0]["data"]["hero"]["portraitBackgroundImageUrl"] =
            serde_json::json!("https://cdn2.unrealengine.com.example.org/cover.jpg");
        assert!(product_image(&invalid, "Example").is_none());
        assert_eq!(product_slug("Example Game"), Some("example-game".into()));
    }
}

/// Copy a validated manual cover into app-owned storage so the original can move.
pub fn store_manual(path: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Invalid manual artwork ID".into());
    }
    decode(path).ok_or("Invalid cover image")?;
    let directory = cache::path()
        .and_then(|p| p.parent().map(|p| p.join("artwork")))
        .ok_or("Artwork storage unavailable")?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let destination = directory.join(format!("manual-{id}.img"));
    std::fs::copy(path, &destination).map_err(|e| e.to_string())?;
    Ok(destination)
}
