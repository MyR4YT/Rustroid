use std::collections::HashMap;
use std::env;
use std::io::Cursor;

use catroid_project::{SoundEvent, SoundStopEvent};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};

use crate::assets::Assets;

pub struct AudioBackend {
    stream: Option<OutputStream>,
    active: HashMap<(String, String), Vec<Sink>>,
    pub played: usize,
    pub stopped: usize,
}

impl AudioBackend {
    pub fn new() -> Self {
        let stream = if env::var_os("CATROID_DISABLE_AUDIO").is_some() {
            None
        } else {
            match OutputStreamBuilder::open_default_stream() {
                Ok(stream) => Some(stream),
                Err(error) => {
                    eprintln!("áudio indisponível; vídeo continuará: {error}");
                    None
                }
            }
        };
        Self {
            stream,
            active: HashMap::new(),
            played: 0,
            stopped: 0,
        }
    }

    fn prune(&mut self) {
        self.active
            .values_mut()
            .for_each(|sinks| sinks.retain(|sink| !sink.empty()));
    }

    pub fn play(&mut self, scene: &str, event: &SoundEvent, assets: &mut Assets) {
        self.prune();
        let Some(stream) = &self.stream else {
            return;
        };
        let bytes = match assets.sound_bytes(scene, &event.file_name) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        let source = match Decoder::new(Cursor::new(bytes.as_ref().clone())) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("{scene}/sounds/{}: {error}", event.file_name);
                return;
            }
        };
        let sink = Sink::connect_new(stream.mixer());
        sink.append(source);
        self.active
            .entry((scene.to_owned(), event.file_name.clone()))
            .or_default()
            .push(sink);
        self.played += 1;
    }

    pub fn stop_previous_scene(&mut self, previous: &str, next: Option<&str>) {
        if next == Some(previous) {
            return;
        }
        let keys: Vec<_> = self
            .active
            .keys()
            .filter(|(scene, _)| scene == previous)
            .cloned()
            .collect();
        for key in keys {
            if let Some(sinks) = self.active.remove(&key) {
                for sink in sinks {
                    sink.stop();
                }
                self.stopped += 1;
            }
        }
    }

    pub fn stop(&mut self, scene: &str, event: &SoundStopEvent) {
        if let Some(sinks) = self.active.remove(&(scene.to_owned(), event.file_name.clone())) {
            for sink in sinks {
                sink.stop();
            }
            self.stopped += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn decode(path: &Path, scene: &str, file: &str) {
        if !path.exists() {
            eprintln!("projeto externo ausente: {}", path.display());
            return;
        }
        let mut assets = Assets::new(path);
        let bytes = assets.sound_bytes(scene, file).expect("asset de áudio");
        let mut decoder = Decoder::new(Cursor::new(bytes.as_ref().clone())).expect("decoder");
        assert!(decoder.next().is_some(), "sem amostras: {scene}/{file}");
    }

    #[test]
    fn troca_de_cena_para_apenas_os_sons_anteriores() {
        let mut backend = AudioBackend {
            stream: None,
            active: HashMap::from([
                (("menu".into(), "theme.ogg".into()), Vec::new()),
                (("menu".into(), "click.ogg".into()), Vec::new()),
                (("1-1".into(), "game.ogg".into()), Vec::new()),
            ]),
            played: 0,
            stopped: 0,
        };
        backend.stop_previous_scene("menu", Some("1-1"));
        assert_eq!(backend.stopped, 2);
        assert_eq!(backend.active.len(), 1);
        assert!(backend.active.contains_key(&("1-1".into(), "game.ogg".into())));
        backend.stop_previous_scene("1-1", Some("1-1"));
        assert_eq!(backend.stopped, 2);
        assert_eq!(backend.active.len(), 1);
    }

    #[test]
    fn decodifica_ogg_do_pvz_e_mp3_do_duststorm() {
        decode(
            Path::new(r"C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat"),
            "menu",
            "buttonclick.ogg",
        );
        decode(
            Path::new(r"C:/Users/Gilvania/Downloads/Duststorm v1.1.9_build3 (cap2test).newtrobat (1).zip"),
            "Treinamento",
            "tiro.mp3",
        );
    }
}
