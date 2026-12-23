use crate::game::Game;
use crate::odds::{Solver, Spot, points};
use crate::rng::Rng;

/// Milliseconds from the card landing to the hand landing.
#[derive(Clone, Copy, Debug)]
pub struct Speed {
    pub mean: f64,
}

impl Speed {
    /// Normal plus an exponential tail, the usual fit for human reaction times.
    pub fn react(self, rng: &mut Rng) -> f64 {
        self.mean - 50.0 + 30.0 * rng.normal() + 50.0 * rng.exp()
    }

    /// A blind slap is timed to the flip, so reaction speed doesn't matter.
    pub fn blind(self, rng: &mut Rng) -> f64 {
        (60.0 + 30.0 * rng.normal()).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Info {
    /// Looks at the top two cards.
    Top,
    /// Counts every card in the pile.
    Pile,
    /// Remembers every card ever shown, and where it went.
    Perfect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bot {
    /// Only slaps what it sees.
    React,
    /// Slaps blind on every card.
    Always,
    /// Slaps blind once the pile has this many points, whatever is on top.
    Flat(u32),
    /// The short version you can use at a table.
    Rule,
    /// Uses the solver but counts cards instead of points.
    Cards,
    /// Slaps blind when the solver says it gains points. `caution` scales the cost of a miss.
    Ev { info: Info, caution: f64 },
}

/// What a bot knows about the race before the game starts.
pub struct Matchup {
    pub solver: Solver,
    pub edge: f64,
}

impl Matchup {
    pub fn new(me: Speed, them: Speed) -> Self {
        let mut rng = Rng::new(1);
        let n = 200_000;
        let (mut react, mut blind) = (0, 0);
        for _ in 0..n {
            let theirs = them.react(&mut rng);
            react += (me.react(&mut rng) < theirs) as u32;
            blind += (me.blind(&mut rng) < theirs) as u32;
        }
        let race = react as f64 / n as f64;
        Matchup {
            solver: Solver::new(race),
            edge: blind as f64 / n as f64 - race,
        }
    }
}

impl Bot {
    /// Decide before the next card lands whether to slap it blind.
    pub fn slaps_blind(self, game: &Game, me: usize, matchup: &Matchup) -> bool {
        let (top, under) = game.top_two();
        if top == 0 || !game.can_slap(me) {
            return false;
        }
        let i_flip = game.flipper() == me;
        let left = game.challenge().map_or(0, |c| c.left);
        let spot = Spot {
            i_flip,
            left,
            top,
            under,
        };
        let has_cards = game.cards(me) > 0;
        match self {
            Bot::React => false,
            Bot::Always => true,
            Bot::Flat(min) => has_cards && pile_points(game) >= min as f64,
            Bot::Rule => has_cards && pile_points(game) >= rule(i_flip, left),
            Bot::Cards => {
                let odds = matchup.solver.odds(spot, &spot.fresh_deck());
                has_cards
                    && odds.hit * matchup.edge * (game.pile_size() as f64 + 1.0)
                        > odds.lost * game.burn() as f64
            }
            Bot::Ev { info, caution } => {
                let next = game.remembered_top(game.flipper());
                let weights = match (info, next) {
                    (Info::Top, _) => spot.fresh_deck(),
                    (Info::Perfect, Some(rank)) => {
                        let mut only = [0.0; 15];
                        only[rank as usize] = 1.0;
                        only
                    }
                    (Info::Perfect, None) => game.never_seen(),
                    (Info::Pile, _) => {
                        let mut left = [4.0; 15];
                        left[0] = 0.0;
                        left[1] = 0.0;
                        game.pile_ranks().for_each(|r| left[r as usize] -= 1.0);
                        left
                    }
                };
                let odds = matchup.solver.odds(spot, &weights);
                // Broke players get locked out on a miss, which costs far more than a card.
                let affordable = has_cards || odds.hit == 1.0;
                let burn = caution * game.burn() as f64;
                affordable
                    && odds.gain(
                        pile_points(game) + game.burned_cards() as f64,
                        matchup.edge,
                        burn,
                    ) > 0.0
            }
        }
    }
}

/// Points you can see. Burned cards are face down.
fn pile_points(game: &Game) -> f64 {
    game.pile_ranks().map(points).sum()
}

/// Points needed to slap blind, from `table`, by chances left.
/// With no face card out the pile is worth nothing, so never.
fn rule(i_flip: bool, left: u8) -> f64 {
    let theirs = [f64::INFINITY, 10.0, 9.0, 7.0, 6.0];
    let mine = [f64::INFINITY, 4.0, 4.0, 6.0, 7.0];
    let needs = if i_flip { theirs } else { mine };
    needs[left as usize]
}

impl std::str::FromStr for Bot {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let ev = |info| Bot::Ev { info, caution: 1.0 };
        if let Some(n) = s.strip_prefix("flat") {
            return n
                .parse()
                .map(Bot::Flat)
                .map_err(|_| format!("{s} needs a number, like flat7"));
        }
        match s {
            "react" => Ok(Bot::React),
            "always" => Ok(Bot::Always),
            "rule" => Ok(Bot::Rule),
            "cards" => Ok(Bot::Cards),
            "ev" => Ok(ev(Info::Top)),
            "count" => Ok(ev(Info::Pile)),
            "memory" => Ok(ev(Info::Perfect)),
            _ => Err(format!(
                "unknown bot {s}, try react, always, flat7, rule, cards, ev, count or memory"
            )),
        }
    }
}
