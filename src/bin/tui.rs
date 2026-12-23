use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};

use puzzle2048::game::{Dir, Game};

fn main() -> io::Result<()> {
    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(stdout, EnterAlternateScreen, Hide)?;

    let result = run(&mut stdout);

    execute!(stdout, Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    result
}

fn new_game() -> Game {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1);
    Game::new(4, seed)
}

fn run(out: &mut impl Write) -> io::Result<()> {
    let mut game = new_game();

    loop {
        let status = if game.is_over() {
            "Игра окончена! R — заново, Q — выход"
        } else if game.is_won() {
            "Победа! Можно продолжить. R — заново, Q — выход"
        } else {
            "Стрелки / WASD — ход, R — заново, Q — выход"
        };
        render(out, &game, status)?;

        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        let dir = match key.code {
            KeyCode::Left | KeyCode::Char('a' | 'h') => Some(Dir::Left),
            KeyCode::Right | KeyCode::Char('d' | 'l') => Some(Dir::Right),
            KeyCode::Up | KeyCode::Char('w' | 'k') => Some(Dir::Up),
            KeyCode::Down | KeyCode::Char('s' | 'j') => Some(Dir::Down),
            KeyCode::Char('r') => {
                game = new_game();
                None
            }
            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
            _ => None,
        };

        if let Some(dir) = dir {
            if !game.is_over() {
                game.make_move(dir);
            }
        }
    }
}

fn tile_color(value: u32) -> Color {
    match value {
        2 => Color::White,
        4 => Color::Grey,
        8 => Color::Yellow,
        16 => Color::DarkYellow,
        32 => Color::Red,
        64 => Color::DarkRed,
        128 | 256 => Color::Green,
        512 | 1024 | 2048 => Color::Magenta,
        _ => Color::Cyan,
    }
}

fn render(out: &mut impl Write, game: &Game, status: &str) -> io::Result<()> {
    let sep = format!("+{}", "------+".repeat(game.size()));

    queue!(out, MoveTo(0, 0), Clear(ClearType::All))?;
    queue!(out, Print(format!("2048    Счёт: {}\r\n\r\n", game.score())))?;
    queue!(out, Print(format!("{sep}\r\n")))?;

    for row in game.cells().chunks(game.size()) {
        queue!(out, Print("|"))?;
        for &value in row {
            let label = if value == 0 {
                String::new()
            } else {
                value.to_string()
            };
            queue!(
                out,
                SetForegroundColor(tile_color(value)),
                Print(format!("{label:^6}")),
                ResetColor,
                Print("|")
            )?;
        }
        queue!(out, Print(format!("\r\n{sep}\r\n")))?;
    }

    queue!(out, Print(format!("\r\n{status}\r\n")))?;
    out.flush()
}
