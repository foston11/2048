//! Игровая логика 2048: без ввода-вывода, полностью тестируемая.

pub const MIN_SIZE: usize = 3;
pub const MAX_SIZE: usize = 6;

/// Клетка доски: (строка, столбец).
pub type Cell = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// Простой генератор xorshift64, чтобы не тянуть внешние зависимости.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Перемещение одной плитки за ход — нужно для анимации.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slide {
    pub from: Cell,
    pub to: Cell,
    /// Значение плитки до слияния.
    pub value: u32,
}

#[derive(Clone, Debug, Default)]
pub struct MoveResult {
    /// Все плитки, что были на доске до хода (включая оставшиеся на месте).
    pub slides: Vec<Slide>,
    /// Клетки, где произошло слияние, и новое значение.
    pub merges: Vec<(Cell, u32)>,
    pub spawned: Option<(Cell, u32)>,
    pub gained: u32,
}

#[derive(Clone, Debug)]
pub struct Game {
    size: usize,
    cells: Vec<u32>,
    score: u32,
    rng: Rng,
}

impl Game {
    pub fn new(size: usize, seed: u64) -> Self {
        let size = size.clamp(MIN_SIZE, MAX_SIZE);
        let mut game = Game {
            size,
            cells: vec![0; size * size],
            score: 0,
            rng: Rng::new(seed),
        };
        game.spawn();
        game.spawn();
        game
    }

    /// Восстанавливает партию. `None`, если данные некорректны.
    pub fn from_parts(size: usize, cells: Vec<u32>, score: u32, seed: u64) -> Option<Self> {
        let valid_size = (MIN_SIZE..=MAX_SIZE).contains(&size);
        let valid_cells = cells.len() == size * size
            && cells.iter().all(|&v| v == 0 || (v >= 2 && v.is_power_of_two()));
        (valid_size && valid_cells).then(|| Game {
            size,
            cells,
            score,
            rng: Rng::new(seed),
        })
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn cells(&self) -> &[u32] {
        &self.cells
    }

    pub fn get(&self, (r, c): Cell) -> u32 {
        self.cells[r * self.size + c]
    }

    pub fn score(&self) -> u32 {
        self.score
    }

    pub fn max_tile(&self) -> u32 {
        self.cells.iter().copied().max().unwrap_or(0)
    }

    /// Плитка, которую нужно собрать для победы.
    pub fn target(&self) -> u32 {
        target_for(self.size)
    }

    pub fn is_won(&self) -> bool {
        self.max_tile() >= self.target()
    }

    pub fn is_over(&self) -> bool {
        !self.can_move()
    }

    /// Есть ли хотя бы один допустимый ход (пустая клетка или пара равных соседей).
    pub fn can_move(&self) -> bool {
        let n = self.size;
        (0..n).any(|r| {
            (0..n).any(|c| {
                let v = self.get((r, c));
                v == 0
                    || (c + 1 < n && self.get((r, c + 1)) == v)
                    || (r + 1 < n && self.get((r + 1, c)) == v)
            })
        })
    }

    /// Выполняет ход. `None`, если доска не изменилась.
    pub fn make_move(&mut self, dir: Dir) -> Option<MoveResult> {
        let n = self.size;
        let mut next = vec![0; n * n];
        let mut result = MoveResult::default();

        for line in 0..n {
            let values: Vec<u32> = (0..n).map(|i| self.get(self.pos(line, i, dir))).collect();
            let slid = slide_line(&values);
            result.gained += slid.points;

            for (from, to) in slid.moves {
                result.slides.push(Slide {
                    from: self.pos(line, from, dir),
                    to: self.pos(line, to, dir),
                    value: values[from],
                });
            }
            for (i, &value) in slid.values.iter().enumerate() {
                let (r, c) = self.pos(line, i, dir);
                next[r * n + c] = value;
            }
            for i in slid.merged {
                result.merges.push((self.pos(line, i, dir), slid.values[i]));
            }
        }

        if next == self.cells {
            return None;
        }
        self.cells = next;
        self.score = self.score.saturating_add(result.gained);
        result.spawned = self.spawn();
        Some(result)
    }

    /// Переводит (линия, позиция в линии) в клетку доски.
    /// Позиция 0 — край, к которому сдвигаются плитки.
    fn pos(&self, line: usize, idx: usize, dir: Dir) -> Cell {
        let last = self.size - 1;
        match dir {
            Dir::Left => (line, idx),
            Dir::Right => (line, last - idx),
            Dir::Up => (idx, line),
            Dir::Down => (last - idx, line),
        }
    }

    fn spawn(&mut self) -> Option<(Cell, u32)> {
        let empty: Vec<usize> = (0..self.cells.len())
            .filter(|&i| self.cells[i] == 0)
            .collect();
        if empty.is_empty() {
            return None;
        }
        let i = empty[(self.rng.next_u64() % empty.len() as u64) as usize];
        let value = if self.rng.next_u64() % 10 == 0 { 4 } else { 2 };
        self.cells[i] = value;
        Some(((i / self.size, i % self.size), value))
    }
}

pub fn target_for(size: usize) -> u32 {
    match size {
        3 => 512,
        4 => 2048,
        5 => 4096,
        _ => 8192,
    }
}

pub struct SlidLine {
    pub values: Vec<u32>,
    /// (откуда, куда) для каждой непустой плитки.
    pub moves: Vec<(usize, usize)>,
    /// Позиции, где произошло слияние.
    pub merged: Vec<usize>,
    pub points: u32,
}

/// Сдвигает линию к началу и объединяет равные соседние плитки (один раз за ход).
pub fn slide_line(line: &[u32]) -> SlidLine {
    let mut out = SlidLine {
        values: vec![0; line.len()],
        moves: Vec::new(),
        merged: Vec::new(),
        points: 0,
    };
    let mut k = 0;
    // Можно ли ещё приклеить плитку к той, что стоит в позиции k - 1.
    let mut open = false;

    for (i, &v) in line.iter().enumerate().filter(|(_, v)| **v != 0) {
        if open && out.values[k - 1] == v {
            out.values[k - 1] = v.saturating_mul(2);
            out.points = out.points.saturating_add(v.saturating_mul(2));
            out.moves.push((i, k - 1));
            out.merged.push(k - 1);
            open = false;
        } else {
            out.values[k] = v;
            out.moves.push((i, k));
            k += 1;
            open = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(cells: [u32; 16]) -> Game {
        Game::from_parts(4, cells.to_vec(), 0, 1).unwrap()
    }

    #[test]
    fn slide_moves_and_merges() {
        assert_eq!(slide_line(&[0, 2, 0, 4]).values, [2, 4, 0, 0]);
        let pair = slide_line(&[2, 2, 0, 0]);
        assert_eq!((pair.values, pair.points), (vec![4, 0, 0, 0], 4));
    }

    #[test]
    fn slide_merges_only_once_per_move() {
        assert_eq!(slide_line(&[2, 2, 2, 2]).values, [4, 4, 0, 0]);
        assert_eq!(slide_line(&[2, 2, 4, 0]).values, [4, 4, 0, 0]);
        assert_eq!(slide_line(&[4, 2, 2, 0]).values, [4, 4, 0, 0]);
    }

    #[test]
    fn move_reports_animation_data() {
        let mut game = board([2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let res = game.make_move(Dir::Right).unwrap();
        assert_eq!(res.merges, [((0, 3), 4)]);
        assert_eq!(res.slides.len(), 2);
        assert!(res.slides.iter().all(|s| s.to == (0, 3) && s.value == 2));
        assert!(res.spawned.is_some());
        assert_eq!(game.score(), 4);
    }

    #[test]
    fn vertical_moves_work() {
        let mut game = board([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0]);
        game.make_move(Dir::Down).unwrap();
        assert_eq!(game.get((3, 0)), 4);
        game.make_move(Dir::Up).unwrap();
        assert_eq!(game.get((0, 0)), 4);
    }

    #[test]
    fn no_op_move_changes_nothing() {
        let mut game = board([2, 4, 8, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let before = game.cells().to_vec();
        assert!(game.make_move(Dir::Left).is_none());
        assert_eq!(game.cells(), before);
    }

    #[test]
    fn detects_game_over_and_win() {
        assert!(board([2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]).is_over());
        assert!(!board([2, 2, 4, 2, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]).is_over());
        let mut game = board([1024, 1024, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!game.is_won());
        game.make_move(Dir::Left);
        assert!(game.is_won());
    }

    #[test]
    fn every_size_starts_with_two_tiles() {
        for size in MIN_SIZE..=MAX_SIZE {
            let game = Game::new(size, 42);
            assert_eq!(game.cells().len(), size * size);
            assert_eq!(game.cells().iter().filter(|&&v| v != 0).count(), 2);
        }
    }

    #[test]
    fn rejects_broken_data() {
        assert!(Game::from_parts(4, vec![0; 15], 0, 1).is_none());
        assert!(Game::from_parts(4, vec![3; 16], 0, 1).is_none());
        assert!(Game::from_parts(9, vec![0; 81], 0, 1).is_none());
    }
}
