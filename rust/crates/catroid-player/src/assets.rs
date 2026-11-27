use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use catroid_project::Scene;
use macroquad::prelude::{FilterMode, Image, Texture2D};
use zip::ZipArchive;

pub struct Assets {
    source_path: PathBuf,
    textures: HashMap<(String, String), Texture2D>,
    failed_textures: HashSet<(String, String)>,
    sound_bytes: HashMap<(String, String), Arc<Vec<u8>>>,
}

impl Assets {
    pub fn new(source_path: impl Into<PathBuf>) -> Self {
        Self {
            source_path: source_path.into(),
            textures: HashMap::new(),
            failed_textures: HashSet::new(),
            sound_bytes: HashMap::new(),
        }
    }

    fn read_bytes(path: &Path, scene: &str, folder: &str, file_name: &str) -> Result<Vec<u8>, String> {
        if file_name.is_empty() {
            return Err("asset sem nome de arquivo".into());
        }
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut archive = ZipArchive::new(file).map_err(|error| error.to_string())?;
        for candidate in [
            format!("{scene}/{folder}/{file_name}"),
            format!("{folder}/{file_name}"),
        ] {
            let Ok(mut entry) = archive.by_name(&candidate) else {
                continue;
            };
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .map_err(|error| format!("{candidate}: {error}"))?;
            return Ok(bytes);
        }
        Err(format!("asset ausente: {scene}/{folder}/{file_name}"))
    }

    pub fn texture(&mut self, scene: &str, file_name: &str) -> Option<Texture2D> {
        let key = (scene.to_owned(), file_name.to_owned());
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.clone());
        }
        if self.failed_textures.contains(&key) {
            return None;
        }
        let bytes = Self::read_bytes(&self.source_path, scene, "images", file_name)
            .map_err(|error| eprintln!("{error}"))
            .ok()?;
        let texture = match Image::from_file_with_format(&bytes, None) {
            Ok(image) => Texture2D::from_image(&image),
            Err(error) => {
                eprintln!("{scene}/images/{file_name}: {error}");
                self.failed_textures.insert(key);
                return None;
            }
        };
        texture.set_filter(FilterMode::Nearest);
        self.textures.insert(key, texture.clone());
        Some(texture)
    }

    pub fn preload_scene(&mut self, scene: &Scene) -> (usize, usize) {
        let mut loaded = 0;
        let mut failed = 0;
        for look in scene.sprites.iter().flat_map(|sprite| &sprite.looks) {
            if look.file_name.is_empty() {
                continue;
            }
            let key = (scene.name.clone(), look.file_name.clone());
            if self.textures.contains_key(&key) || self.failed_textures.contains(&key) {
                continue;
            }
            if self.texture(&scene.name, &look.file_name).is_some() {
                loaded += 1;
            } else {
                failed += 1;
            }
        }
        (loaded, failed)
    }

    pub fn sound_bytes(&mut self, scene: &str, file_name: &str) -> Result<Arc<Vec<u8>>, String> {
        let key = (scene.to_owned(), file_name.to_owned());
        if let Some(bytes) = self.sound_bytes.get(&key) {
            return Ok(Arc::clone(bytes));
        }
        let bytes = Arc::new(Self::read_bytes(&self.source_path, scene, "sounds", file_name)?);
        self.sound_bytes.insert(key, Arc::clone(&bytes));
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use catroid_project::load_catrobat;

    use super::*;

    #[test]
    fn le_look_real_diretamente_do_catrobat() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let path = root.join("catroid-project/tests/fixtures/testTouchesActorOrObjectWithRotation.catrobat");
        let project = load_catrobat(&path).expect("fixture real");
        let scene = &project.scenes[0];
        let look = scene
            .sprites
            .iter()
            .flat_map(|sprite| &sprite.looks)
            .find(|look| !look.file_name.is_empty())
            .expect("look com arquivo");
        let bytes = Assets::read_bytes(&path, &scene.name, "images", &look.file_name)
            .expect("bytes da imagem");
        assert!(!bytes.is_empty());
        Image::from_file_with_format(&bytes, None).expect("PNG/JPEG válido");
    }
}
