//! Just enough chess to check and replay a game score: legal moves, SAN and
//! FEN.

const PAWN: i8 = 1;
const KNIGHT: i8 = 2;
const BISHOP: i8 = 3;
const ROOK: i8 = 4;
const QUEEN: i8 = 5;
const KING: i8 = 6;
/// Castling rights: white short and long, then black short and long, with the
/// squares the king and the rook start on.
const CASTLES: [(u8, i8, usize, usize); 4] = [(1, 1, 4, 7), (2, 1, 4, 0), (4, -1, 60, 63), (8, -1, 60, 56)];

/// Squares are numbered from a1 along the ranks; white pieces are positive.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Position {
    squares: [i8; 64],
    side: i8,
    castling: u8,
    passant: Option<usize>,
    pub number: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    from: usize,
    to: usize,
    promotion: i8,
}

pub fn square_name(square: usize) -> String {
    format!("{}{}", (b'a' + (square % 8) as u8) as char, square / 8 + 1)
}

impl Move {
    /// "e2e4", "e7e8q"; castling is the king's two-square step.
    pub fn uci(self) -> String {
        let piece = ["", "", "n", "b", "r", "q"][self.promotion as usize];
        format!("{}{}{piece}", square_name(self.from), square_name(self.to))
    }
}

impl Position {
    pub fn start() -> Self {
        Position::from_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").expect("the start position")
    }

    pub fn white_to_move(&self) -> bool {
        self.side > 0
    }

    /// A position that can arise in a game: one king each, no pawn on a back
    /// rank, castling rights and the en passant square borne out by the board,
    /// and the side that has just moved not in check.
    pub fn from_fen(fen: &str) -> Option<Self> {
        let mut fields = fen.split_whitespace();
        let ranks: Vec<&str> = fields.next()?.split('/').collect();
        if ranks.len() != 8 {
            return None;
        }
        let mut squares = [0i8; 64];
        for (rank, text) in ranks.iter().rev().enumerate() {
            let mut file = 0usize;
            for c in text.chars() {
                if let Some(empty) = c.to_digit(10) {
                    file += empty as usize;
                    continue;
                }
                let piece = "pnbrqk".find(c.to_ascii_lowercase())? as i8 + 1;
                if file > 7 || (piece == PAWN && (rank == 0 || rank == 7)) {
                    return None;
                }
                squares[rank * 8 + file] = if c.is_ascii_uppercase() { piece } else { -piece };
                file += 1;
            }
            if file != 8 {
                return None;
            }
        }
        if [KING, -KING].iter().any(|k| squares.iter().filter(|p| *p == k).count() != 1) {
            return None;
        }
        let side = match fields.next().unwrap_or("w") {
            "w" => 1,
            "b" => -1,
            _ => return None,
        };
        let mut castling = 0;
        let rights = fields.next().unwrap_or("-");
        if rights != "-" {
            for c in rights.chars() {
                let (bit, colour, king, rook) = CASTLES["KQkq".find(c)?];
                if squares[king] != KING * colour || squares[rook] != ROOK * colour {
                    return None;
                }
                castling |= bit;
            }
        }
        let passant = match fields.next().unwrap_or("-") {
            "-" => None,
            text => {
                let &[file @ b'a'..=b'h', rank @ (b'3' | b'6')] = text.as_bytes() else { return None };
                let square = (rank - b'1') as usize * 8 + (file - b'a') as usize;
                if (rank == b'6') != (side > 0) {
                    return None;
                }
                // The pawn that made the double step stands past the square,
                // which it and the square it left are now empty of.
                let (pawn, left) = if side > 0 { (square - 8, square + 8) } else { (square + 8, square - 8) };
                if squares[square] != 0 || squares[left] != 0 || squares[pawn] != -side * PAWN {
                    return None;
                }
                Some(square)
            }
        };
        let number = fields.nth(1).and_then(|n| n.parse().ok()).unwrap_or(1).clamp(1, 10_000);
        let position = Position { squares, side, castling, passant, number };
        (!position.in_check(-side)).then_some(position)
    }

    fn attacked(&self, square: usize, by: i8) -> bool {
        let (rank, file) = ((square / 8) as i32, (square % 8) as i32);
        let at = |r: i32, f: i32| ((0..8).contains(&r) && (0..8).contains(&f)).then(|| self.squares[(r * 8 + f) as usize]);
        let behind = rank - i32::from(by);
        if at(behind, file - 1) == Some(PAWN * by) || at(behind, file + 1) == Some(PAWN * by) {
            return true;
        }
        const KNIGHTS: [(i32, i32); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
        if KNIGHTS.iter().any(|&(r, f)| at(rank + r, file + f) == Some(KNIGHT * by)) {
            return true;
        }
        const RAYS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        for (i, &(r, f)) in RAYS.iter().enumerate() {
            let slider = if i < 4 { ROOK } else { BISHOP };
            for step in 1..8 {
                match at(rank + r * step, file + f * step) {
                    None => break,
                    Some(0) => continue,
                    Some(p) => {
                        if p == QUEEN * by || p == slider * by || (step == 1 && p == KING * by) {
                            return true;
                        }
                        break;
                    }
                }
            }
        }
        false
    }

    fn in_check(&self, side: i8) -> bool {
        self.squares.iter().position(|&p| p == KING * side).is_some_and(|king| self.attacked(king, -side))
    }

    /// Whether the piece on `from` moves that way, leaving check aside.
    fn reaches(&self, from: usize, to: usize) -> bool {
        let (piece, target) = (self.squares[from] * self.side, self.squares[to] * self.side);
        if piece <= 0 || target > 0 || from == to {
            return false;
        }
        let ranks = (to / 8) as i32 - (from / 8) as i32;
        let files = (to % 8) as i32 - (from % 8) as i32;
        let clear = || {
            let step = ranks.signum() * 8 + files.signum();
            (1..ranks.abs().max(files.abs())).all(|n| self.squares[(from as i32 + step * n) as usize] == 0)
        };
        match piece {
            PAWN => {
                let forward = i32::from(self.side);
                let first = if self.side > 0 { 1 } else { 6 };
                if files == 0 {
                    target == 0 && (ranks == forward || (ranks == 2 * forward && from / 8 == first && clear()))
                } else {
                    files.abs() == 1 && ranks == forward && (target < 0 || self.passant == Some(to))
                }
            }
            KNIGHT => ranks.abs() * files.abs() == 2,
            BISHOP => ranks.abs() == files.abs() && clear(),
            ROOK => (ranks == 0 || files == 0) && clear(),
            QUEEN => (ranks == 0 || files == 0 || ranks.abs() == files.abs()) && clear(),
            _ => (ranks.abs() <= 1 && files.abs() <= 1) || (ranks == 0 && files.abs() == 2 && self.may_castle(from, to)),
        }
    }

    fn may_castle(&self, from: usize, to: usize) -> bool {
        CASTLES.iter().any(|&(bit, colour, king, rook)| {
            let toward: i32 = if rook > king { 1 } else { -1 };
            colour == self.side
                && self.castling & bit != 0
                && from == king
                && to as i32 == king as i32 + 2 * toward
                && self.squares[rook] == ROOK * colour
                && (king.min(rook) + 1..king.max(rook)).all(|s| self.squares[s] == 0)
                // Not out of or through check; `play` refuses into it.
                && !self.attacked(king, -colour)
                && !self.attacked((king as i32 + toward) as usize, -colour)
        })
    }

    /// The position after a move that `reaches`; `None` if it leaves the king
    /// in check.
    fn after(&self, m: Move) -> Option<Position> {
        let mut next = *self;
        let piece = next.squares[m.from];
        let pawn = piece.abs() == PAWN;
        if pawn && Some(m.to) == self.passant {
            next.squares[(m.to as i32 - 8 * i32::from(self.side)) as usize] = 0;
        }
        if piece.abs() == KING && m.from.abs_diff(m.to) == 2 {
            let (rook, beside) = if m.to > m.from { (m.from + 3, m.from + 1) } else { (m.from - 4, m.from - 1) };
            next.squares[beside] = next.squares[rook];
            next.squares[rook] = 0;
        }
        next.squares[m.from] = 0;
        next.squares[m.to] = if m.promotion > 0 { m.promotion * self.side } else { piece };
        if next.in_check(self.side) {
            return None;
        }
        for &(bit, _, king, rook) in &CASTLES {
            if [m.from, m.to].iter().any(|s| *s == king || *s == rook) {
                next.castling &= !bit;
            }
        }
        next.passant = (pawn && m.from.abs_diff(m.to) == 16).then(|| (m.from + m.to) / 2);
        next.pass_turn();
        Some(next)
    }

    fn pass_turn(&mut self) {
        if self.side < 0 {
            self.number = self.number.saturating_add(1);
        }
        self.side = -self.side;
    }

    /// A null move, which annotators write as "--" or "Z0".
    pub fn pass(&self) -> Position {
        let mut next = *self;
        next.passant = None;
        next.pass_turn();
        next
    }

    /// The move written in algebraic notation and the position after it, if
    /// exactly one legal move reads that way.
    pub fn play(&self, san: &str) -> Option<(Move, Position)> {
        let text = san.trim_end_matches(['+', '#', '!', '?']);
        let castle = match text {
            "O-O" | "0-0" => Some(2i32),
            "O-O-O" | "0-0-0" => Some(-2),
            _ => None,
        };
        if let Some(step) = castle {
            let from = if self.side > 0 { 4 } else { 60 };
            let to = (from as i32 + step) as usize;
            if self.squares[from] != KING * self.side || !self.reaches(from, to) {
                return None;
            }
            let m = Move { from, to, promotion: 0 };
            return self.after(m).map(|p| (m, p));
        }
        if !text.is_ascii() {
            return None;
        }
        let mut bytes = text.as_bytes();
        let letter = |b: u8| b"NBRQK".iter().position(|&p| p == b).map(|i| i as i8 + KNIGHT);
        let piece = bytes.first().copied().and_then(letter).unwrap_or(PAWN);
        if piece != PAWN {
            bytes = &bytes[1..];
        }
        let mut promotion = 0;
        if let Some(p) = bytes.last().copied().and_then(letter) {
            if piece != PAWN || p == KING {
                return None;
            }
            promotion = p;
            bytes = &bytes[..bytes.len() - 1];
            bytes = bytes.strip_suffix(b"=").unwrap_or(bytes);
        }
        let (&[.., file @ b'a'..=b'h', rank @ b'1'..=b'8'], true) = (bytes, bytes.len() <= 5) else { return None };
        let to = (rank - b'1') as usize * 8 + (file - b'a') as usize;
        if (piece == PAWN && (rank == b'1' || rank == b'8')) != (promotion > 0) {
            return None;
        }
        let (mut from_file, mut from_rank) = (None, None);
        for &b in &bytes[..bytes.len() - 2] {
            match b {
                b'a'..=b'h' => from_file = Some((b - b'a') as usize),
                b'1'..=b'8' => from_rank = Some((b - b'1') as usize),
                b'x' | b'-' => {}
                _ => return None,
            }
        }
        if piece == PAWN && from_file.is_none() {
            from_file = Some(to % 8);
        }
        let mut found = None;
        for from in 0..64 {
            if self.squares[from] != piece * self.side
                || from_file.is_some_and(|f| from % 8 != f)
                || from_rank.is_some_and(|r| from / 8 != r)
                || !self.reaches(from, to)
            {
                continue;
            }
            let m = Move { from, to, promotion };
            if let Some(next) = self.after(m) {
                if found.replace((m, next)).is_some() {
                    return None;
                }
            }
        }
        found
    }

    /// Every legal move; only the counting test needs them all.
    #[cfg(test)]
    fn moves(&self) -> Vec<Position> {
        let mut all = Vec::new();
        for from in 0..64 {
            for to in 0..64 {
                if !self.reaches(from, to) {
                    continue;
                }
                let promotes = self.squares[from].abs() == PAWN && (to / 8 == 0 || to / 8 == 7);
                let kinds: &[i8] = if promotes { &[KNIGHT, BISHOP, ROOK, QUEEN] } else { &[0] };
                all.extend(kinds.iter().filter_map(|&promotion| self.after(Move { from, to, promotion })));
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::Position;

    fn count(p: &Position, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        p.moves().iter().map(|next| count(next, depth - 1)).sum()
    }

    // The published move counts: they catch any rule of movement gone wrong.
    #[test]
    fn move_counts() {
        assert_eq!(count(&Position::start(), 4), 197_281);
        let busy = Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -").unwrap();
        assert_eq!(count(&busy, 3), 97_862);
        let ends = Position::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -").unwrap();
        assert_eq!(count(&ends, 4), 43_238);
        let promoting = Position::from_fen("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8").unwrap();
        assert_eq!(count(&promoting, 3), 62_379);
    }

    #[test]
    fn algebraic_notation() {
        let play = |fen: &str, san: &str| Position::from_fen(fen).unwrap().play(san).map(|(m, _)| m.uci());
        // Two knights, two rooks on a file, a pinned knight that needs no mark.
        assert_eq!(play("4k3/8/8/8/8/5N2/8/1N2K3 w - -", "Nbd2").as_deref(), Some("b1d2"));
        assert_eq!(play("4k3/8/8/8/8/5N2/8/1N2K3 w - -", "Nd2"), None);
        assert_eq!(play("4k3/8/8/8/R7/8/8/R3K3 w - -", "R1a3").as_deref(), Some("a1a3"));
        assert_eq!(play("4r1k1/8/8/8/8/4N3/8/1N2K3 w - -", "Nc2+?").as_deref(), None);
        assert_eq!(play("4r1k1/8/8/8/8/4N3/8/1N2K3 w - -", "Nc3").as_deref(), Some("b1c3"));
        // En passant, promotion with and without "=", castling both ways.
        assert_eq!(play("4k3/8/8/3pP3/8/8/8/4K3 w - d6", "exd6").as_deref(), Some("e5d6"));
        assert_eq!(play("4k3/P7/8/8/8/8/8/4K3 w - -", "a8=Q+").as_deref(), Some("a7a8q"));
        assert_eq!(play("4k3/P7/8/8/8/8/8/4K3 w - -", "a8N").as_deref(), Some("a7a8n"));
        assert_eq!(play("4k3/P7/8/8/8/8/8/4K3 w - -", "a8"), None);
        assert_eq!(play("r3k2r/8/8/8/8/8/8/R3K2R b KQkq -", "O-O-O").as_deref(), Some("e8c8"));
        assert_eq!(play("r3k2r/8/8/8/8/8/8/R3K2R w KQkq -", "0-0#").as_deref(), Some("e1g1"));
        assert_eq!(play("4kr2/8/8/8/8/8/8/R3K2R w KQ -", "O-O"), None);
    }

    #[test]
    fn positions_that_cannot_be() {
        for fen in [
            "8/8/8/8/8/8/8/4K3 w - -",             // no black king
            "4k3/8/8/8/8/8/8/3KK3 w - -",          // two white kings
            "P3k3/8/8/8/8/8/8/4K3 w - -",          // a pawn on the back rank
            "4k3/8/8/8/8/8/8/4K3 w KQ -",          // castling without rooks
            "4k3/8/8/8/8/8/8/4K3 w - e6",          // en passant without a pawn
            "4k3/8/8/8/8/8/8/4R1K1 w - -",         // the side that moved is in check
            "4k3/8/8/8/8/8/4K3 w - -",             // seven ranks
            "4k4/8/8/8/8/8/8/4K3 w - -",           // nine files
            "",
        ] {
            assert!(Position::from_fen(fen).is_none(), "{fen}");
        }
        assert!(Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 9").is_some_and(|p| p.number == 9));
    }
}
