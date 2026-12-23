//! Графическая версия 2048.

mod gui;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use macroquad::prelude::*;

use gui::draw::{View, HEIGHT, WIDTH};
use gui::effects::{ease_out_back, ease_out_cubic, Effects};
use gui::sound::{Sfx, Sounds};
use gui::theme::{mix, with_alpha, Theme};
use puzzle2048::game::{target_for, Cell, Dir, Game, MoveResult, MAX_SIZE, MIN_SIZE};
use puzzle2048::storage::{self, Save};

const SLIDE_TIME: f32 = 0.11;
const POP_TIME: f32 = 0.18;
const UNDO_LIMIT: usize = 5;
const BOARD: Rect = Rect { x: 24.0, y: 180.0, w: 512.0, h: 512.0 };

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Menu,
    Playing,
}

#[derive(Clone, Copy, PartialEq)]
enum Overlay {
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
    history: Vec<Game>,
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
    quit: bool,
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
        Theme::new(self.save.dark)
    }

    fn play(&self, sfx: Sfx) {
        if self.save.sound {
            self.sounds.play(sfx);
        }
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
    }

    fn new_game(&mut self) {
        let game = Game::new(self.save.size, seed());
        self.record_before = self.save.best(game.size());
        self.save.game = Some(game);
        self.save.win_seen = false;
        self.history.clear();
        self.shown_score = 0.0;
        self.persist();
        self.go(Screen::Playing);
    }

    fn resume(&mut self) {
        let Some(game) = &self.save.game else {
            return self.new_game();
        };
        self.shown_score = game.score() as f32;
        self.record_before = self.save.best(game.size());
        let over = game.is_over();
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
        // Предыдущий ход мог только что открыть окно победы.
        if self.overlay.is_some() {
            return;
        }
        let Some(game) = &mut self.save.game else { return };
        let before = game.clone();
        let Some(result) = game.make_move(dir) else { return };

        let (size, score) = (game.size(), game.score());
        self.history.push(before);
        if self.history.len() > UNDO_LIMIT {
            self.history.remove(0);
        }
        self.save.record(size, score);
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
        let (size, won, over) = (game.size(), game.is_won(), game.is_over());
        let theme = self.theme();

        let mut biggest = 0;
        for &(cell, value) in &merges {
            let r = cell_at(size, cell);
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

    fn undo(&mut self) {
        let Some(previous) = self.history.pop() else { return };
        self.shown_score = previous.score() as f32;
        self.save.game = Some(previous);
        self.anim = None;
        self.overlay = None;
        self.effects.clear();
        self.play(Sfx::Click);
        self.persist();
    }

    /// Кнопка с подсветкой при наведении. Возвращает `true` при клике.
    fn button(&mut self, view: View, id: &'static str, r: Rect, label: &str, primary: bool, enabled: bool) -> bool {
        let theme = self.theme();
        let mouse = view.mouse();
        let over = enabled && r.contains(mouse);
        let h = self.hover.entry(id).or_insert(0.0);
        *h += ((over as u8 as f32) - *h) * (get_frame_time() * 14.0).min(1.0);
        let h = *h;

        let pressed = over && is_mouse_button_down(MouseButton::Left);
        let lift = if pressed { 1.0 } else { -3.0 * h };
        let base = if primary { theme.accent } else { theme.panel };
        let alpha = if enabled { 1.0 } else { 0.4 };
        let body = Rect::new(r.x, r.y + lift, r.w, r.h);
        view.rrect(Rect::new(r.x, r.y + 3.0, r.w, r.h), 14.0, Color::new(0.0, 0.0, 0.0, 0.18 * alpha));
        view.rrect(body, 14.0, with_alpha(mix(base, WHITE, 0.12 * h), alpha));
        view.text(label, body.center(), 20.0, &self.bold, with_alpha(WHITE, alpha));

        let clicked = enabled && self.click.is_some_and(|p| r.contains(p));
        if clicked {
            self.click = None;
            self.play(Sfx::Click);
        }
        clicked
    }

    /// Кнопка, требующая второго нажатия, если `risky`.
    fn confirm_button(&mut self, view: View, id: &'static str, r: Rect, label: &str, primary: bool, risky: bool) -> bool {
        let armed = self.confirm.is_some_and(|(c, _)| c == id);
        let text = if armed { "Точно заново?" } else { label };
        self.button(view, id, r, text, primary, true) && self.confirmed(id, risky)
    }

    /// `true`, если действие не рискованное или это повторное нажатие.
    fn confirmed(&mut self, id: &'static str, risky: bool) -> bool {
        if risky && !self.confirm.is_some_and(|(c, _)| c == id) {
            self.confirm = Some((id, 2.5));
            return false;
        }
        self.confirm = None;
        true
    }

    /// Перезапуск с клавиатуры: посреди партии нужно нажать дважды.
    fn restart_confirmed(&mut self) -> bool {
        let risky = self.save.game.as_ref().is_some_and(|g| g.score() > 0 && !g.is_over());
        self.confirmed("restart", risky)
    }

    fn update(&mut self, dt: f32) {
        self.fade = (self.fade - dt * 4.0).max(0.0);
        self.effects.update(dt);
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
        if pressed(&[KeyCode::M]) {
            self.save.sound = !self.save.sound;
            self.persist();
        }
        if pressed(&[KeyCode::T]) {
            self.save.dark = !self.save.dark;
            self.persist();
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
            return self.go(Screen::Menu);
        }
        if pressed(&[KeyCode::U, KeyCode::Z, KeyCode::Backspace]) {
            self.undo();
        }
        if pressed(&[KeyCode::R]) && self.restart_confirmed() {
            return self.new_game();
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

    fn draw_background(&self) {
        let theme = self.theme();
        clear_background(theme.bg_bottom);
        let bands = 48;
        let h = screen_height() / bands as f32;
        for i in 0..bands {
            let color = mix(theme.bg_top, theme.bg_bottom, i as f32 / bands as f32);
            draw_rectangle(0.0, i as f32 * h, screen_width(), h + 1.0, color);
        }
    }

    fn draw_menu(&mut self, view: View) {
        let theme = self.theme();
        let time = get_time() as f32;

        // Плавающие плитки на фоне.
        for i in 0..9 {
            let f = i as f32;
            let side = 46.0 + (i % 3) as f32 * 18.0;
            let x = (f * 137.0) % (WIDTH - side);
            let y = HEIGHT - (time * (14.0 + f * 3.0) + f * 191.0) % (HEIGHT + side * 2.0);
            let value = 2u32 << i;
            let sway = (time * 0.7 + f).sin() * 12.0;
            view.tile(Rect::new(x + sway, y, side, side), value, theme.tile(value), &self.black, 0.14);
        }

        // Логотип из четырёх плиток.
        for (i, (digit, value)) in [("2", 8), ("0", 64), ("4", 512), ("8", 2048)].iter().enumerate() {
            let bob = (time * 2.0 - i as f32 * 0.6).sin() * 6.0;
            let r = Rect::new(76.0 + i as f32 * 104.0, 70.0 + bob, 96.0, 96.0);
            let (bg, fg) = theme.tile(*value);
            view.rrect(Rect::new(r.x, r.y + 5.0, r.w, r.h), 16.0, Color::new(0.0, 0.0, 0.0, 0.22));
            view.rrect(r, 16.0, bg);
            view.text(digit, r.center(), 62.0, &self.black, fg);
        }
        let goal = format!("Соберите плитку {}", target_for(self.save.size));
        view.text(&goal, vec2(WIDTH / 2.0, 212.0), 22.0, &self.bold, theme.text_soft);

        let wide = |y| Rect::new(120.0, y, 320.0, 58.0);
        let resume = self.can_resume();
        if resume && self.button(view, "resume", wide(256.0), "Продолжить", true, true) {
            return self.resume();
        }
        let new_y = if resume { 328.0 } else { 292.0 };
        if self.confirm_button(view, "new", wide(new_y), "Новая игра", !resume, resume) {
            return self.new_game();
        }

        view.text("Размер поля", vec2(WIDTH / 2.0, 426.0), 18.0, &self.bold, theme.text_soft);
        const IDS: [&str; 4] = ["s3", "s4", "s5", "s6"];
        for (i, size) in (MIN_SIZE..=MAX_SIZE).enumerate() {
            let r = Rect::new(82.0 + i as f32 * 101.0, 448.0, 93.0, 52.0);
            let label = format!("{size}×{size}");
            let selected = self.save.size == size;
            if self.button(view, IDS[i], r, &label, selected, true) {
                self.save.size = size;
                self.persist();
            }
        }
        let best = format!("Рекорд: {}", self.save.best(self.save.size));
        view.text(&best, vec2(WIDTH / 2.0, 532.0), 22.0, &self.bold, theme.text);

        let theme_label = if self.save.dark { "Тема: тёмная" } else { "Тема: светлая" };
        if self.button(view, "theme", Rect::new(82.0, 570.0, 194.0, 48.0), theme_label, false, true) {
            self.save.dark = !self.save.dark;
            self.persist();
        }
        let sound_label = if self.save.sound { "Звук: вкл" } else { "Звук: выкл" };
        if self.button(view, "sound", Rect::new(284.0, 570.0, 194.0, 48.0), sound_label, false, true) {
            self.save.sound = !self.save.sound;
            self.persist();
        }
        if self.button(view, "quit", Rect::new(180.0, 640.0, 200.0, 48.0), "Выход", false, true) {
            self.quit = true;
        }
        view.text("Enter — играть   F11 — весь экран", vec2(WIDTH / 2.0, 732.0), 16.0, &self.bold, theme.text_soft);
    }

    fn score_box(&self, view: View, r: Rect, title: &str, value: u32) {
        let theme = self.theme();
        view.rrect(r, 14.0, theme.panel);
        let soft = Color::new(1.0, 1.0, 1.0, 0.6);
        view.text(title, vec2(r.x + r.w / 2.0, r.y + 19.0), 14.0, &self.bold, soft);
        view.text(&value.to_string(), vec2(r.x + r.w / 2.0, r.y + 45.0), 26.0, &self.black, WHITE);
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
        let size = game.size();

        view.text("2048", vec2(104.0, 52.0), 58.0, &self.black, theme.text);
        let goal = format!("цель: {}", game.target());
        view.text(&goal, vec2(104.0, 90.0), 16.0, &self.bold, theme.text_soft);
        self.score_box(view, Rect::new(284.0, 24.0, 124.0, 68.0), "СЧЁТ", self.shown_score.round() as u32);
        self.score_box(view, Rect::new(412.0, 24.0, 124.0, 68.0), "РЕКОРД", self.save.best(size));

        // Пока открыто окно, кнопки под ним не нажимаются.
        let click = if self.overlay.is_some() { self.click.take() } else { None };

        if self.button(view, "menu", Rect::new(24.0, 114.0, 130.0, 46.0), "Меню", false, true) {
            return self.go(Screen::Menu);
        }
        let undo = format!("Отменить ({})", self.history.len());
        let can_undo = !self.history.is_empty();
        if self.button(view, "undo", Rect::new(166.0, 114.0, 196.0, 46.0), &undo, false, can_undo) {
            self.undo();
            return;
        }
        let risky = game.score() > 0 && !game.is_over();
        if self.confirm_button(view, "restart", Rect::new(374.0, 114.0, 162.0, 46.0), "Заново", true, risky) {
            return self.new_game();
        }

        let shaken = view.shifted(self.effects.offset());
        self.draw_board(shaken, &game);
        view.text(
            "Стрелки, WASD или свайп мышью · U — отмена · R — заново",
            vec2(WIDTH / 2.0, 728.0),
            16.0,
            &self.bold,
            theme.text_soft,
        );

        self.effects.draw_floaters(view, &self.black, theme.accent);
        self.click = click;
        self.draw_overlay(view, &game);
    }

    fn draw_overlay(&mut self, view: View, game: &Game) {
        let Some(overlay) = self.overlay else { return };
        if self.overlay_time < 0.0 {
            return;
        }
        let theme = self.theme();
        let k = ease_out_cubic(self.overlay_time / 0.35);
        view.rrect(BOARD, 20.0, with_alpha(theme.bg_bottom, 0.86 * k));
        let view = view.shifted(vec2(0.0, (1.0 - k) * 30.0));

        let (title, subtitle) = match overlay {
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
                    return self.new_game();
                }
                let can_undo = !self.history.is_empty();
                if self.button(view, "back", wide(484.0), "Отменить ход", false, can_undo) {
                    self.undo();
                }
            }
        }
    }

    fn frame(&mut self) {
        let view = View::fit();
        self.click = is_mouse_button_pressed(MouseButton::Left).then(|| view.mouse());
        self.input(view);
        self.update(get_frame_time().min(0.05));

        self.draw_background();
        match self.screen {
            Screen::Menu => self.draw_menu(view),
            Screen::Playing => self.draw_game(view),
        }
        self.effects.draw_particles(view);
        if self.fade > 0.0 {
            let color = with_alpha(self.theme().bg_bottom, self.fade);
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
        history: Vec::new(),
        effects: Effects::default(),
        hover: HashMap::new(),
        click: None,
        swipe_from: None,
        confirm: None,
        shown_score: 0.0,
        record_before: 0,
        fade: 1.0,
        fullscreen: false,
        quit: false,
    };
    macroquad::rand::srand(seed());

    while !app.quit {
        app.frame();
        next_frame().await;
    }
}
