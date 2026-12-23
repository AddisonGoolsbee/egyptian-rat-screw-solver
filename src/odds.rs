use crate::game::{RANKS, Rank, chances, picture};

/// What a card is worth, in average cards. Rounded from `values`. A deck adds up to 52.
pub fn points(rank: Rank) -> f64 {
    match rank {
        11 => 6.0,
        12 => 3.0,
        13 | 14 => 2.0,
        _ => 0.0,
    }
}

/// A two player spot, right before a card lands.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub i_flip: bool,
    /// Chances left for the flipper. 0 when no face card is being answered.
    pub left: u8,
    pub top: Rank,
    pub under: Rank,
}

impl Spot {
    pub fn all() -> impl Iterator<Item = Spot> {
        let ranks = || std::iter::once(0).chain(RANKS);
        [false, true].into_iter().flat_map(move |i_flip| {
            (0..5).flat_map(move |left| {
                ranks().flat_map(move |under| {
                    RANKS.filter(move |&t| t != under).map(move |top| Spot {
                        i_flip,
                        left,
                        top,
                        under,
                    })
                })
            })
        })
    }

    pub fn slot(self) -> usize {
        ((self.i_flip as usize * 5 + self.left as usize) * 15 + self.under as usize) * 15
            + self.top as usize
    }

    fn is_slap(self, rank: Rank) -> bool {
        rank == self.top || rank == self.under
    }

    /// Four of each rank, minus the two cards we can see.
    pub fn fresh_deck(self) -> [f64; 15] {
        let mut weights = [0.0; 15];
        for r in RANKS {
            weights[r as usize] =
                4.0 - (r == self.top) as u8 as f64 - (r == self.under) as u8 as f64;
        }
        weights
    }

    /// Where a card that isn't a slap leaves us. Err(true) means I just won the pile.
    fn after(self, rank: Rank) -> Result<Spot, bool> {
        let next = Spot {
            top: rank,
            under: self.top,
            ..self
        };
        match (chances(rank), self.left) {
            (0, 0) => Ok(Spot {
                i_flip: !self.i_flip,
                ..next
            }),
            (0, 1) => Err(!self.i_flip),
            (0, left) => Ok(Spot {
                left: left - 1,
                ..next
            }),
            (left, _) => Ok(Spot {
                i_flip: !self.i_flip,
                left,
                ..next
            }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Odds {
    /// The next card makes a slap.
    pub hit: f64,
    /// Points the landing card adds, counting only slaps.
    pub landing: f64,
    /// It doesn't, and the other player ends up with the pile, burned card included.
    pub lost: f64,
}

impl Odds {
    /// Points gained by slapping blind instead of waiting to see the card.
    /// `edge` is how much more often a blind slap wins the race than a reaction does.
    pub fn gain(self, pile: f64, edge: f64, burn: f64) -> f64 {
        (self.hit * pile + self.landing) * edge - self.lost * burn
    }

    /// Points the pile needs, before the card lands, for a blind slap to pay.
    pub fn breakeven(self, edge: f64, burn: f64) -> f64 {
        (self.lost * burn / edge - self.landing) / self.hit
    }
}

/// `Spot::slot` is always below this.
pub const SLOTS: usize = 2 * 5 * 15 * 15;

/// Chance that I end up with the current pile, for every spot.
pub struct Solver {
    win: Vec<f64>,
}

impl Solver {
    /// `race` is my chance of winning a slap when both players react.
    pub fn new(race: f64) -> Self {
        let mut solver = Solver {
            win: vec![0.5; SLOTS],
        };
        loop {
            let mut change = 0.0f64;
            for spot in Spot::all() {
                let odds = solver.odds(spot, &spot.fresh_deck());
                let value = odds.hit * race + 1.0 - odds.hit - odds.lost;
                let old = std::mem::replace(&mut solver.win[spot.slot()], value);
                change = change.max((value - old).abs());
            }
            if change < 1e-12 {
                return solver;
            }
        }
    }

    pub fn win(&self, spot: Spot) -> f64 {
        self.win[spot.slot()]
    }

    /// Points I get for each of my plans (rows) against each of theirs, in `Plan` order.
    /// `race` is how often I win a real slap for each pair of plans.
    pub fn standoff(
        &self,
        spot: Spot,
        pile: f64,
        burn: f64,
        race: &[[f64; 3]; 3],
    ) -> [[f64; 3]; 3] {
        let weights = spot.fresh_deck();
        let total: f64 = weights.iter().sum();
        let mut game = [[0.0; 3]; 3];
        for r in RANKS {
            let p = weights[r as usize] / total;
            let early = [false, picture(r), true];
            // On anything but a picture, planning for one is the same as reacting.
            let speed = |plan: usize| if early[plan] { plan } else { 0 };
            for (mine, row) in game.iter_mut().enumerate() {
                for (theirs, cell) in row.iter_mut().enumerate() {
                    if spot.is_slap(r) {
                        *cell += p * (pile + points(r)) * race[speed(mine)][speed(theirs)];
                        continue;
                    }
                    let win = match spot.after(r) {
                        Ok(next) => self.win(next),
                        Err(won) => won as u8 as f64,
                    };
                    *cell -= p * burn * (1.0 - win) * early[mine] as u8 as f64;
                    *cell += p * burn * win * early[theirs] as u8 as f64;
                }
            }
        }
        game
    }

    /// `weights` is how likely each rank is to come next. It needn't sum to 1.
    pub fn odds(&self, spot: Spot, weights: &[f64; 15]) -> Odds {
        self.odds_if(spot, weights, |_| true)
    }

    /// The same, counting only cards where `slaps` is true. The rest are left for a normal reaction.
    pub fn odds_if(&self, spot: Spot, weights: &[f64; 15], slaps: fn(Rank) -> bool) -> Odds {
        let total: f64 = weights.iter().sum();
        let mut odds = Odds {
            hit: 0.0,
            landing: 0.0,
            lost: 0.0,
        };
        for r in RANKS.filter(|&r| slaps(r)) {
            let p = weights[r as usize] / total;
            if spot.is_slap(r) {
                odds.hit += p;
                odds.landing += p * points(r);
            } else {
                odds.lost += p * match spot.after(r) {
                    Ok(next) => 1.0 - self.win(next),
                    Err(mine) => !mine as u8 as f64,
                };
            }
        }
        odds
    }
}

/// Best mix of rows in a 3x3 zero sum game where rows want the number high.
pub fn equilibrium(game: &[[f64; 3]; 3]) -> [f64; 3] {
    const SETS: [&[usize]; 7] = [&[0], &[1], &[2], &[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]];
    for rows in SETS {
        for cols in SETS.into_iter().filter(|c| c.len() == rows.len()) {
            let mine = level(rows, cols, |r, c| game[r][c]);
            let theirs = level(cols, rows, |c, r| game[r][c]);
            let (Some((mine, value)), Some((theirs, _))) = (mine, theirs) else {
                continue;
            };
            let safe =
                (0..3).all(|c| (0..3).map(|r| mine[r] * game[r][c]).sum::<f64>() > value - 1e-9);
            let capped =
                (0..3).all(|r| (0..3).map(|c| theirs[c] * game[r][c]).sum::<f64>() < value + 1e-9);
            if safe && capped {
                return mine;
            }
        }
    }
    unreachable!("every zero sum game has an equilibrium")
}

/// Weights on `mix` that make every column in `against` pay the same, and what it pays.
fn level(
    mix: &[usize],
    against: &[usize],
    pay: impl Fn(usize, usize) -> f64,
) -> Option<([f64; 3], f64)> {
    let n = mix.len();
    let mut m = [[0.0; 5]; 4];
    for (i, &c) in against.iter().enumerate() {
        for (j, &r) in mix.iter().enumerate() {
            m[i][j] = pay(r, c);
        }
        m[i][n] = -1.0;
    }
    m[n][..n].fill(1.0);
    m[n][n + 1] = 1.0;
    for i in 0..=n {
        let pivot = (i..=n).max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))?;
        m.swap(i, pivot);
        if m[i][i].abs() < 1e-12 {
            return None;
        }
        let row = m[i];
        for k in (0..=n).filter(|&k| k != i) {
            let f = m[k][i] / row[i];
            m[k].iter_mut().zip(row).for_each(|(x, y)| *x -= f * y);
        }
    }
    let solved = |i: usize| m[i][n + 1] / m[i][i];
    let mut weights = [0.0; 3];
    for (j, &r) in mix.iter().enumerate() {
        weights[r] = solved(j);
    }
    weights
        .iter()
        .all(|&w| w > -1e-9)
        .then(|| (weights, solved(n)))
}
