//! Сохранение рекорда и текущей партии в текстовый файл.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::game::Game;

#[derive(Clone, Debug, Default)]
pub struct Save {
    pub best: u32,
    /// Победа в текущей партии уже показана.
    pub win_seen: bool,
    pub game: Option<Game>,
}

impl Save {
    pub fn record(&mut self, score: u32) {
        self.best = self.best.max(score);
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("best={}\nwin_seen={}\n", self.best, self.win_seen);
        if let Some(g) = &self.game {
            let cells: Vec<String> = g.cells().iter().map(u32::to_string).collect();
            out += &format!("game={};{};{}\n", g.size(), g.score(), cells.join(","));
        }
        out
    }

    /// Разбирает файл сохранения. Повреждённые строки пропускаются.
    pub fn from_text(text: &str, seed: u64) -> Self {
        let mut save = Save::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "best" => save.best = value.parse().unwrap_or(0),
                "win_seen" => save.win_seen = value == "true",
                "game" => save.game = parse_game(value, seed),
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

fn parse_game(value: &str, seed: u64) -> Option<Game> {
    let mut parts = value.split(';');
    let size = parts.next()?.parse().ok()?;
    let score = parts.next()?.parse().ok()?;
    let cells = parts
        .next()?
        .split(',')
        .map(|x| x.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    Game::from_parts(size, cells, score, seed)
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
            win_seen: true,
            game: Some(Game::new(4, 7)),
            ..Save::default()
        };
        save.record(1234);
        save.record(10);

        let loaded = Save::from_text(&save.to_text(), 1);
        assert_eq!(loaded.best, 1234);
        assert!(loaded.win_seen);
        assert_eq!(loaded.game.unwrap().cells(), save.game.unwrap().cells());
    }

    #[test]
    fn garbage_gives_defaults() {
        let save = Save::from_text("best=abc\ngame=4;1;2,3\n???", 1);
        assert_eq!(save.best, 0);
        assert!(save.game.is_none());
    }
}
