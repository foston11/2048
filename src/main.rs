//! Графическая версия 2048.
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod gui;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use macroquad::prelude::*;

use gui::draw::{View, HEIGHT, WIDTH};
use gui::effects::{ease_out_back, ease_out_cubic, Effects};
use gui::sound::{Sfx, Sounds};
use gui::theme::{mix, with_alpha, Theme};
use puzzle2048::game::{Cell, Dir, Game, MoveResult};
use puzzle2048::storage::{self, Save};

/// Размер поля фиксирован.
const SIZE: usize = 4;
const SLIDE_TIME: f32 = 0.11;
const POP_TIME: f32 = 0.18;
/// Длительность волны по «2048» после нажатия.
const LOGO_TIME: f32 = 0.75;
const BOARD: Rect = Rect { x: 24.0, y: 180.0, w: 512.0, h: 512.0 };

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Playing,
}

#[derive(Clone, Copy, PartialEq)]
enum Overlay {
    Pause,
    Win,
    Over,
}

struct Anim {
    result: MoveResult,
    time: f32,
    landed: bool,
}

struct App {
    save: Save,
    path: PathBuf,
    sounds: Sounds,
    bold: Font,
    black: Font,
    screen: Screen,
    overlay: Option<Overlay>,
    /// Сколько секунд назад показано (или запланировано, если < 0) окно.
    overlay_time: f32,
    anim: Option<Anim>,
    effects: Effects,
    hover: HashMap<&'static str, f32>,
    /// Клик в этом кадре; первая нажатая кнопка забирает его.
    click: Option<Vec2>,
    swipe_from: Option<Vec2>,
    /// Кнопка, ждущая подтверждения, и оставшееся время.
    confirm: Option<(&'static str, f32)>,
    shown_score: f32,
    record_before: u32,
    fade: f32,
    fullscreen: bool,
    /// Сколько секунд прошло после нажатия на «2048».
    logo_age: f32,
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1)
}

fn cell_rect(size: usize, (row, col): (f32, f32)) -> Rect {
    let gap = 90.0 / (size as f32 + 4.0);
    let side = (BOARD.w - gap * (size as f32 + 1.0)) / size as f32;
    Rect::new(
        BOARD.x + gap + col * (side + gap),
        BOARD.y + gap + row * (side + gap),
        side,
        side,
    )
}

fn cell_at(size: usize, (r, c): Cell) -> Rect {
    cell_rect(size, (r as f32, c as f32))
}

fn scaled(r: Rect, k: f32) -> Rect {
    Rect::new(r.x + r.w * (1.0 - k) / 2.0, r.y + r.h * (1.0 - k) / 2.0, r.w * k, r.h * k)
}

impl App {
    fn theme(&self) -> Theme {
        Theme::new()
    }

    fn play(&self, sfx: Sfx) {
        self.sounds.play(sfx);
    }

    fn persist(&self) {
        if let Err(e) = self.save.write(&self.path) {
            eprintln!("не удалось сохранить игру: {e}");
        }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.fade = 1.0;
        self.overlay = None;
        self.anim = None;
        self.confirm = None;
        self.swipe_from = None;
        self.effects.clear();
        self.logo_age = LOGO_TIME;
    }

    fn new_game(&mut self) {
        self.record_before = self.save.best;
        self.save.game = Some(Game::new(SIZE, seed()));
        self.save.win_seen = false;
        self.shown_score = 0.0;
        self.persist();
        self.go(Screen::Playing);
    }

    fn resume(&mut self) {
        let Some(game) = &self.save.game else {
            return self.new_game();
        };
        self.shown_score = game.score() as f32;
        let over = game.is_over();
        self.record_before = self.save.best;
        self.go(Screen::Playing);
        if over {
            self.overlay = Some(Overlay::Over);
            self.overlay_time = 0.0;
        }
    }

    fn can_resume(&self) -> bool {
        self.save.game.as_ref().is_some_and(|g| !g.is_over())
    }

    fn make_move(&mut self, dir: Dir) {
        if self.overlay.is_some() {
            return;
        }
        self.land();
        // Предыдущий ход мог только что открыть окно победы или поражения.
        if self.overlay.is_some() {
            return;
        }
        let Some(game) = &mut self.save.game else { return };
        let Some(result) = game.make_move(dir) else { return };
        let score = game.score();

        self.save.record(score);
        self.anim = Some(Anim { result, time: 0.0, landed: false });
        self.persist();
    }

    /// Эффекты в момент, когда плитки доехали до мест.
    fn land(&mut self) {
        let Some(anim) = &mut self.anim else { return };
        if anim.landed {
            return;
        }
        anim.landed = true;
        let merges = anim.result.merges.clone();
        let gained = anim.result.gained;
        let Some(game) = &self.save.game else { return };
        let (won, over) = (game.is_won(), game.is_over());
        let theme = self.theme();

        let mut biggest = 0;
        for &(cell, value) in &merges {
            let r = cell_at(SIZE, cell);
            let count = 8 + value.trailing_zeros() as usize * 2;
            self.effects.burst(r.center(), r.w * 0.45, theme.tile(value).0, count, r.w * 3.0);
            biggest = biggest.max(value);
        }
        if biggest > 0 {
            self.play(Sfx::Merge(biggest));
            self.effects.float_text(format!("+{gained}"), vec2(228.0, 74.0));
        } else {
            self.play(Sfx::Slide);
        }
        if biggest >= 128 {
            self.effects.shake((biggest.trailing_zeros() as f32 - 5.0) * 2.5);
        }

        if won && !self.save.win_seen {
            self.save.win_seen = true;
            self.overlay = Some(Overlay::Win);
            self.overlay_time = -0.35;
            self.persist();
        } else if over {
            self.overlay = Some(Overlay::Over);
            self.overlay_time = -0.7;
        }
    }

    /// Наведение и клик по области. Возвращает (подсветка, нажата, клик).
    fn hit(&mut self, view: View, id: &'static str, r: Rect, enabled: bool) -> (f32, bool, bool) {
        let over = enabled && r.contains(view.mouse());
        let h = self.hover.entry(id).or_insert(0.0);
        *h += ((over as u8 as f32) - *h) * (get_frame_time() * 14.0).min(1.0);
        let h = *h;
        let pressed = over && is_mouse_button_down(MouseButton::Left);
        let clicked = enabled && self.click.is_some_and(|p| r.contains(p));
        if clicked {
            self.click = None;
            self.play(Sfx::Click);
        }
        (h, pressed, clicked)
    }

    /// Плоская кнопка. Возвращает `true` при клике.
    fn button(&mut self, view: View, id: &'static str, r: Rect, label: &str, primary: bool, enabled: bool) -> bool {
        let theme = self.theme();
        let (h, pressed, clicked) = self.hit(view, id, r, enabled);
        let (base, fg) = if primary { (theme.accent, WHITE) } else { (theme.panel, theme.text) };
        let alpha = if enabled { 1.0 } else { 0.4 };
        let body = if pressed { scaled(r, 0.97) } else { scaled(r, 1.0 + 0.02 * h) };
        view.rrect(body, r.h / 2.0, with_alpha(mix(base, BLACK, 0.05 * h), alpha));
        view.text(label, body.center(), 20.0, &self.bold, with_alpha(fg, alpha));
        clicked
    }

    /// Круглая кнопка паузы; на паузе показывает «продолжить».
    fn pause_button(&mut self, view: View, r: Rect, paused: bool) -> bool {
        let theme = self.theme();
        let (h, pressed, clicked) = self.hit(view, "pause", r, true);
        let body = if pressed { scaled(r, 0.94) } else { scaled(r, 1.0 + 0.05 * h) };
        view.rrect(body, body.w / 2.0, mix(theme.panel, BLACK, 0.05 * h));
        let c = body.center();
        if paused {
            view.triangle(c + vec2(-5.0, -9.0), c + vec2(-5.0, 9.0), c + vec2(10.0, 0.0), theme.text);
        } else {
            for x in [-7.0, 2.0] {
                view.rrect(Rect::new(c.x + x, c.y - 9.0, 5.0, 18.0), 2.0, theme.text);
            }
        }
        clicked
    }

    fn toggle_pause(&mut self) {
        match self.overlay {
            Some(Overlay::Pause) => {
                self.overlay = None;
                self.confirm = None;
            }
            None => {
                // Доводим ход: он мог закончить игру.
                self.land();
                if self.overlay.is_none() {
                    self.overlay = Some(Overlay::Pause);
                    self.overlay_time = 0.0;
                    self.swipe_from = None;
                }
            }
            Some(_) => {}
        }
    }

    /// Волна по «2048»: подъём `i`-го элемента, от 0 до 1 и обратно.
    fn wave(&self, i: usize) -> f32 {
        let t = (self.logo_age - i as f32 * 0.08) / (LOGO_TIME - 0.24);
        if (0.0..1.0).contains(&t) {
            (t * std::f32::consts::PI).sin()
        } else {
            0.0
        }
    }

    fn poke_logo(&mut self) {
        self.logo_age = 0.0;
        self.play(Sfx::Merge(128));
    }

    /// Кнопка, требующая второго нажатия, если `risky`.
    fn confirm_button(&mut self, view: View, id: &'static str, r: Rect, label: &str, primary: bool, risky: bool) -> bool {
        let armed = self.confirm.is_some_and(|(c, _)| c == id);
        let text = if armed { "Точно заново?" } else { label };
        if !self.button(view, id, r, text, primary, true) {
            return false;
        }
        if risky && !armed {
            self.confirm = Some((id, 2.5));
            return false;
        }
        self.confirm = None;
        true
    }

    fn update(&mut self, dt: f32) {
        self.fade = (self.fade - dt * 4.0).max(0.0);
        self.effects.update(dt);
        self.logo_age = (self.logo_age + dt).min(LOGO_TIME);
        if let Some((_, left)) = &mut self.confirm {
            *left -= dt;
            if *left <= 0.0 {
                self.confirm = None;
            }
        }
        if let Some(anim) = &mut self.anim {
            anim.time += dt;
            if anim.time >= SLIDE_TIME {
                let done = anim.time >= SLIDE_TIME + POP_TIME;
                self.land();
                if done {
                    self.anim = None;
                }
            }
        }
        if let Some(overlay) = self.overlay {
            let was_hidden = self.overlay_time < 0.0;
            self.overlay_time += dt;
            if was_hidden && self.overlay_time >= 0.0 {
                match overlay {
                    Overlay::Win => {
                        self.effects.confetti();
                        self.play(Sfx::Win);
                    }
                    Overlay::Over => self.play(Sfx::Lose),
                    Overlay::Pause => {}
                }
            }
        }
        if let Some(game) = &self.save.game {
            let target = game.score() as f32;
            self.shown_score += (target - self.shown_score) * (dt * 12.0).min(1.0);
            if (target - self.shown_score).abs() < 0.5 {
                self.shown_score = target;
            }
        }
    }

    fn input(&mut self, view: View) {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));

        if pressed(&[KeyCode::F11]) {
            self.fullscreen = !self.fullscreen;
            set_fullscreen(self.fullscreen);
        }

        if self.screen == Screen::Menu {
            if pressed(&[KeyCode::Enter, KeyCode::Space]) {
                if self.can_resume() {
                    self.resume();
                } else {
                    self.new_game();
                }
            }
            return;
        }

        if pressed(&[KeyCode::Escape]) {
            return self.toggle_pause();
        }
        let keys = [
            (Dir::Left, [KeyCode::Left, KeyCode::A, KeyCode::H]),
            (Dir::Right, [KeyCode::Right, KeyCode::D, KeyCode::L]),
            (Dir::Up, [KeyCode::Up, KeyCode::W, KeyCode::K]),
            (Dir::Down, [KeyCode::Down, KeyCode::S, KeyCode::J]),
        ];
        if let Some(&(dir, _)) = keys.iter().find(|(_, k)| pressed(k)) {
            self.make_move(dir);
        }

        // Свайп мышью или пальцем по доске.
        if is_mouse_button_pressed(MouseButton::Left) && BOARD.contains(view.mouse()) && self.overlay.is_none() {
            self.swipe_from = Some(view.mouse());
        }
        if is_mouse_button_released(MouseButton::Left) {
            if let Some(from) = self.swipe_from.take() {
                let d = view.mouse() - from;
                if d.length() > 30.0 {
                    let dir = if d.x.abs() > d.y.abs() {
                        if d.x > 0.0 { Dir::Right } else { Dir::Left }
                    } else if d.y > 0.0 {
                        Dir::Down
                    } else {
                        Dir::Up
                    };
                    self.make_move(dir);
                }
            }
        }
    }

    fn draw_menu(&mut self, view: View) {
        let theme = self.theme();

        // Логотип из четырёх плиток.
        let logo = Rect::new(108.0, 186.0, 344.0, 80.0);
        if self.click.is_some_and(|p| logo.contains(p)) {
            self.click = None;
            self.poke_logo();
            for (i, value) in [8, 64, 512, 2048].into_iter().enumerate() {
                let center = vec2(logo.x + 40.0 + i as f32 * 88.0, logo.y + 40.0);
                self.effects.burst(center, 40.0, theme.tile(value).0, 14, 220.0);
            }
        }
        for (i, (digit, value)) in [("2", 8), ("0", 64), ("4", 512), ("8", 2048)].into_iter().enumerate() {
            let k = self.wave(i);
            let base = Rect::new(logo.x + i as f32 * 88.0, logo.y - 22.0 * k, 80.0, 80.0);
            let r = scaled(base, 1.0 + 0.15 * k);
            let (bg, fg) = theme.tile(value);
            view.rrect(r, r.w * 0.2, bg);
            view.text(digit, r.center(), r.w * 0.6, &self.black, fg);
        }

        // Две кнопки — ровно по центру экрана.
        let wide = |y| Rect::new(150.0, y, 260.0, 56.0);
        let top = HEIGHT / 2.0 - 62.0;
        let resume = self.can_resume();
        if self.button(view, "resume", wide(top), "Продолжить", resume, resume) {
            return self.resume();
        }
        if self.confirm_button(view, "new", wide(top + 68.0), "Новая игра", !resume, resume) {
            return self.new_game();
        }

        let best = format!("Рекорд: {}", self.save.best);
        view.text(&best, vec2(WIDTH / 2.0, top + 160.0), 18.0, &self.bold, theme.text_soft);
    }

    fn score_box(&self, view: View, r: Rect, title: &str, value: u32) {
        let theme = self.theme();
        view.rrect(r, 18.0, theme.panel);
        view.text(title, vec2(r.x + r.w / 2.0, r.y + 19.0), 12.0, &self.bold, theme.text_soft);
        view.text(&value.to_string(), vec2(r.x + r.w / 2.0, r.y + 45.0), 26.0, &self.black, theme.text);
    }

    /// Заголовок «2048» на экране игры; по нажатию цифры подпрыгивают.
    fn draw_title(&mut self, view: View) {
        let theme = self.theme();
        if self.click.is_some_and(|p| Rect::new(24.0, 24.0, 170.0, 56.0).contains(p)) {
            self.click = None;
            self.poke_logo();
        }
        let mut x = 26.0;
        for (i, digit) in ["2", "0", "4", "8"].into_iter().enumerate() {
            let k = self.wave(i);
            let width = view.text_width(digit, 58.0, &self.black);
            let color = mix(theme.text, theme.accent, k);
            let center = vec2(x + width / 2.0, 52.0 - 16.0 * k);
            view.text(digit, center, 58.0 * (1.0 + 0.2 * k), &self.black, color);
            x += width;
        }
    }

    fn draw_board(&self, view: View, game: &Game) {
        let theme = self.theme();
        let size = game.size();
        view.rrect(BOARD, 20.0, theme.board);
        for r in 0..size {
            for c in 0..size {
                let cell = cell_at(size, (r, c));
                view.rrect(cell, cell.w * 0.12, theme.cell);
            }
        }

        match &self.anim {
            // Фаза 1: плитки скользят.
            Some(a) if !a.landed => {
                let k = ease_out_cubic(a.time / SLIDE_TIME);
                for s in &a.result.slides {
                    let row = s.from.0 as f32 + (s.to.0 as f32 - s.from.0 as f32) * k;
                    let col = s.from.1 as f32 + (s.to.1 as f32 - s.from.1 as f32) * k;
                    let r = cell_rect(size, (row, col));
                    view.tile(r, s.value, theme.tile(s.value), &self.black, 1.0);
                }
            }
            // Фаза 2: слияния «подпрыгивают», новая плитка вырастает.
            anim => {
                let t = anim.as_ref().map(|a| (a.time - SLIDE_TIME) / POP_TIME);
                for r in 0..size {
                    for c in 0..size {
                        let value = game.get((r, c));
                        if value == 0 {
                            continue;
                        }
                        let mut k = 1.0;
                        if let (Some(a), Some(t)) = (anim, t) {
                            if a.result.spawned.is_some_and(|(cell, _)| cell == (r, c)) {
                                k = ease_out_back(t);
                            } else if a.result.merges.iter().any(|&(cell, _)| cell == (r, c)) {
                                k = 1.0 + 0.18 * (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
                            }
                        }
                        if k > 0.02 {
                            let rect = scaled(cell_at(size, (r, c)), k);
                            view.tile(rect, value, theme.tile(value), &self.black, 1.0);
                        }
                    }
                }
            }
        }
    }

    fn draw_game(&mut self, view: View) {
        let Some(game) = self.save.game.clone() else {
            return self.go(Screen::Menu);
        };
        let theme = self.theme();

        // Пока открыто окно, то, что под ним, не нажимается; кроме паузы.
        let paused = self.overlay == Some(Overlay::Pause);
        let mut held = if self.overlay.is_some() { self.click.take() } else { None };

        self.draw_title(view);
        let goal = format!("цель: {}", game.target());
        view.text(&goal, vec2(90.0, 96.0), 15.0, &self.bold, theme.text_soft);
        self.score_box(view, Rect::new(284.0, 24.0, 124.0, 68.0), "СЧЁТ", self.shown_score.round() as u32);
        self.score_box(view, Rect::new(412.0, 24.0, 124.0, 68.0), "РЕКОРД", self.save.best);

        if self.overlay.is_none() || paused {
            if paused {
                self.click = held.take();
            }
            if self.pause_button(view, Rect::new(488.0, 112.0, 48.0, 48.0), paused) {
                self.toggle_pause();
            }
        }

        let shaken = view.shifted(self.effects.offset());
        self.draw_board(shaken, &game);

        self.effects.draw_floaters(view, &self.black, theme.accent);
        // Клик, не забранный кнопкой паузы, достаётся окну.
        self.click = held.or(self.click);
        self.draw_overlay(view, &game);
    }

    fn draw_overlay(&mut self, view: View, game: &Game) {
        let Some(overlay) = self.overlay else { return };
        if self.overlay_time < 0.0 {
            return;
        }
        let theme = self.theme();
        let k = ease_out_cubic(self.overlay_time / 0.35);
        view.rrect(BOARD, 20.0, with_alpha(theme.bg, 0.92 * k));
        let view = view.shifted(vec2(0.0, (1.0 - k) * 30.0));

        let (title, subtitle) = match overlay {
            Overlay::Pause => ("Пауза", format!("Счёт: {}", game.score())),
            Overlay::Win => ("Победа!", format!("Плитка {} собрана", game.target())),
            Overlay::Over if game.score() > self.record_before => {
                ("Новый рекорд!", format!("Ходов больше нет · {} очков", game.score()))
            }
            Overlay::Over => ("Игра окончена", format!("Ваш счёт: {}", game.score())),
        };
        view.text(title, vec2(WIDTH / 2.0, 320.0), 50.0, &self.black, with_alpha(theme.text, k));
        view.text(&subtitle, vec2(WIDTH / 2.0, 372.0), 20.0, &self.bold, with_alpha(theme.text_soft, k));

        let wide = |y| Rect::new(160.0, y, 240.0, 52.0);
        match overlay {
            Overlay::Pause => {
                if self.button(view, "to-menu", wide(420.0), "В меню", true, true) {
                    self.go(Screen::Menu);
                } else if self.confirm_button(view, "restart", wide(484.0), "Заново", false, true) {
                    self.new_game();
                }
            }
            Overlay::Win => {
                if self.button(view, "keep", wide(420.0), "Играть дальше", true, true) {
                    self.overlay = None;
                    // Если после победной плитки ходов не осталось.
                    if game.is_over() {
                        self.overlay = Some(Overlay::Over);
                        self.overlay_time = 0.0;
                    }
                }
                if self.button(view, "again", wide(484.0), "Новая игра", false, true) {
                    self.new_game();
                }
            }
            Overlay::Over => {
                if self.button(view, "again", wide(420.0), "Сыграть ещё", true, true) {
                    self.new_game();
                }
            }
        }
    }

    fn frame(&mut self) {
        let view = View::fit();
        self.click = is_mouse_button_pressed(MouseButton::Left).then(|| view.mouse());
        self.input(view);
        self.update(get_frame_time().min(0.05));

        clear_background(self.theme().bg);
        match self.screen {
            Screen::Menu => self.draw_menu(view),
            Screen::Playing => self.draw_game(view),
        }
        self.effects.draw_particles(view);
        if self.fade > 0.0 {
            let color = with_alpha(self.theme().bg, self.fade);
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), color);
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "2048".to_owned(),
        window_width: WIDTH as i32,
        window_height: HEIGHT as i32,
        window_resizable: true,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let load_font = |bytes| load_ttf_font_from_bytes(bytes).expect("встроенный шрифт повреждён");
    let path = storage::default_path();
    let mut app = App {
        save: Save::load(&path, seed()),
        path,
        sounds: Sounds::load().await,
        bold: load_font(include_bytes!("../assets/NotoSans-Bold.ttf")),
        black: load_font(include_bytes!("../assets/NotoSans-Black.ttf")),
        screen: Screen::Menu,
        overlay: None,
        overlay_time: 0.0,
        anim: None,
        effects: Effects::default(),
        hover: HashMap::new(),
        click: None,
        swipe_from: None,
        confirm: None,
        shown_score: 0.0,
        record_before: 0,
        fade: 1.0,
        fullscreen: false,
        logo_age: LOGO_TIME,
    };
    macroquad::rand::srand(seed());

    loop {
        app.frame();
        next_frame().await;
    }
}
