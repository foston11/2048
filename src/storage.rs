//! Сохранение настроек, рекордов и текущей партии в текстовый файл.

use std::{fs, io, path::Path, path::PathBuf};

use crate::game::{Game, MAX_SIZE, MIN_SIZE};

const SIZES: usize = MAX_SIZE - MIN_SIZE + 1;

#[derive(Clone, Debug)]
pub struct Save {
    best: [u32; SIZES],
    pub size: usize,
    pub sound: bool,
    pub dark: bool,
    /// Победа в текущей партии уже показана.
    pub win_seen: bool,
    pub game: Option<Game>,
}

impl Default for Save {
    fn default() -> Self {
        Save {
            best: [0; SIZES],
            size: 4,
            sound: true,
            dark: true,
            win_seen: false,
            game: None,
        }
    }
}

impl Save {
    pub fn best(&self, size: usize) -> u32 {
        self.best[size.clamp(MIN_SIZE, MAX_SIZE) - MIN_SIZE]
    }

    pub fn record(&mut self, size: usize, score: u32) {
        let slot = &mut self.best[size.clamp(MIN_SIZE, MAX_SIZE) - MIN_SIZE];
        *slot = (*slot).max(score);
    }

    pub fn to_text(&self) -> String {
        let join = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let mut out = format!(
            "best={}\nsize={}\nsound={}\ndark={}\nwin_seen={}\n",
            join(&self.best),
            self.size,
            self.sound,
            self.dark,
            self.win_seen
        );
        if let Some(g) = &self.game {
            out += &format!("game={};{};{}\n", g.size(), g.score(), join(g.cells()));
        }
        out
    }

    /// Разбирает файл сохранения. Повреждённые строки пропускаются.
    pub fn from_text(text: &str, seed: u64) -> Self {
        let mut save = Save::default();
        let list = |s: &str| s.split(',').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>();

        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "best" => {
                    if let Some(v) = list(value) {
                        for (slot, x) in save.best.iter_mut().zip(v) {
                            *slot = x;
                        }
                    }
                }
                "size" => {
                    if let Ok(n) = value.parse::<usize>() {
                        save.size = n.clamp(MIN_SIZE, MAX_SIZE);
                    }
                }
                "sound" => save.sound = value == "true",
                "dark" => save.dark = value == "true",
                "win_seen" => save.win_seen = value == "true",
                "game" => {
                    let mut parts = value.split(';');
                    let size = parts.next().and_then(|s| s.parse().ok());
                    let score = parts.next().and_then(|s| s.parse().ok());
                    let cells = parts.next().and_then(list);
                    if let (Some(size), Some(score), Some(cells)) = (size, score, cells) {
                        save.game = Game::from_parts(size, cells, score, seed);
                    }
                }
                _ => {}
            }
        }
        save
    }

    pub fn load(path: &Path, seed: u64) -> Self {
        fs::read_to_string(path)
            .map(|t| Save::from_text(&t, seed))
            .unwrap_or_default()
    }

    /// Пишет через временный файл, чтобы не испортить сохранение при сбое.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.to_text())?;
        fs::rename(tmp, path)
    }
}

/// Путь к файлу сохранения в пользовательской папке данных.
pub fn default_path() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_DATA_HOME")
        .or_else(|| var("APPDATA"))
        .or_else(|| var("HOME").map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("puzzle2048/save.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut save = Save {
            size: 5,
            sound: false,
            dark: false,
            game: Some(Game::new(5, 7)),
            ..Save::default()
        };
        save.record(5, 1234);
        save.record(5, 10);

        let loaded = Save::from_text(&save.to_text(), 1);
        assert_eq!(loaded.best(5), 1234);
        assert_eq!((loaded.size, loaded.sound, loaded.dark), (5, false, false));
        assert_eq!(loaded.game.unwrap().cells(), save.game.unwrap().cells());
    }

    #[test]
    fn garbage_gives_defaults() {
        let save = Save::from_text("size=abc\ngame=4;1;2,3\n???", 1);
        assert_eq!(save.size, 4);
        assert!(save.game.is_none());
    }
}
