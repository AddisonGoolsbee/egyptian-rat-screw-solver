use crate::game::{RANKS, Rank, chances};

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
    fn slot(self) -> usize {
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

/// Chance that I end up with the current pile, for every spot.
pub struct Solver {
    win: Vec<f64>,
}

impl Solver {
    /// `race` is my chance of winning a slap when both players react.
    pub fn new(race: f64) -> Self {
        let mut solver = Solver {
            win: vec![0.5; 2 * 5 * 15 * 15],
        };
        let ranks = || std::iter::once(0).chain(RANKS);
        loop {
            let mut change = 0.0f64;
            for i_flip in [false, true] {
                for left in 0..5 {
                    for under in ranks() {
                        for top in RANKS.filter(|&t| t != under) {
                            let spot = Spot {
                                i_flip,
                                left,
                                top,
                                under,
                            };
                            let weights = spot.fresh_deck();
                            let odds = solver.odds(spot, &weights);
                            let value = odds.hit * race + 1.0 - odds.hit - odds.lost;
                            let old = std::mem::replace(&mut solver.win[spot.slot()], value);
                            change = change.max((value - old).abs());
                        }
                    }
                }
            }
            if change < 1e-12 {
                return solver;
            }
        }
    }

    pub fn win(&self, spot: Spot) -> f64 {
        self.win[spot.slot()]
    }

    /// `weights` is how likely each rank is to come next. It needn't sum to 1.
    pub fn odds(&self, spot: Spot, weights: &[f64; 15]) -> Odds {
        let total: f64 = weights.iter().sum();
        let mut odds = Odds {
            hit: 0.0,
            landing: 0.0,
            lost: 0.0,
        };
        for r in RANKS {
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
