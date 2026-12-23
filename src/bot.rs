use crate::game::{Game, Rank, chances, picture};
use crate::odds::{SLOTS, Solver, Spot, equilibrium, points};
use crate::rng::Rng;

/// Milliseconds from the card landing to the hand landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    pub mean: f64,
    /// Seeing that it's J, Q or K, without telling which.
    pub picture: f64,
}

/// What to do about the next card, decided before it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    /// Slap once you see it's a slap.
    React,
    /// Slap as soon as you see a picture, react to anything else.
    Picture,
    /// Slap with the card.
    Blind,
}

fn reaction(mean: f64, rng: &mut Rng) -> f64 {
    mean - 50.0 + 30.0 * rng.normal() + 50.0 * rng.exp()
}

impl Speed {
    /// Normal plus an exponential tail, the usual fit for human reaction times.
    pub fn react(self, rng: &mut Rng) -> f64 {
        reaction(self.mean, rng)
    }

    pub fn picture(self, rng: &mut Rng) -> f64 {
        reaction(self.picture, rng)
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
    /// Reacts, but slaps on any picture when that gains points.
    Picture,
    /// Best of all three plans against someone who only reacts.
    Snap,
    /// Best of all three against someone doing the same.
    Nash,
    /// The table version of `Snap`.
    SnapRule,
    /// Follows the table in the README, row by row.
    Table(&'static Table),
}

/// What a bot knows about the race before the game starts.
pub struct Matchup {
    pub solver: Solver,
    /// How much more often than a reaction these win the race.
    pub edge: f64,
    pub picture_edge: f64,
    /// My chance of winning a real slap, my plan by theirs.
    pub race: [[f64; 3]; 3],
}

impl Matchup {
    #[allow(clippy::needless_range_loop)]
    pub fn new(me: Speed, them: Speed) -> Self {
        let mut rng = Rng::new(1);
        let n = 200_000;
        let mut race = [[0.0; 3]; 3];
        let times = |s: Speed, rng: &mut Rng| [s.react(rng), s.picture(rng), s.blind(rng)];
        for _ in 0..n {
            let (mine, theirs) = (times(me, &mut rng), times(them, &mut rng));
            for (row, m) in race.iter_mut().zip(mine) {
                for (cell, t) in row.iter_mut().zip(theirs) {
                    *cell += (m < t) as u8 as f64 / n as f64;
                }
            }
        }
        if me == them {
            for i in 0..3 {
                for j in 0..=i {
                    let fair = (race[i][j] + 1.0 - race[j][i]) / 2.0;
                    (race[i][j], race[j][i]) = (fair, 1.0 - fair);
                }
            }
        }
        Matchup {
            solver: Solver::new(race[0][0]),
            edge: race[2][0] - race[0][0],
            picture_edge: race[1][0] - race[0][0],
            race,
        }
    }

    /// How often to pick each plan, in `Plan` order.
    pub fn mix(&self, spot: Spot, pile: f64, burn: f64) -> [f64; 3] {
        equilibrium(&self.solver.standoff(spot, pile, burn, &self.race))
    }
}

/// Every answer `Matchup::mix` can give, worked out once.
pub struct Mixes(Vec<[f64; 3]>);

const MAX_PILE: usize = 104;

impl Mixes {
    pub fn new(matchup: &Matchup, burn: usize) -> Self {
        let mut all = vec![[1.0, 0.0, 0.0]; SLOTS * (MAX_PILE + 1)];
        for spot in Spot::all() {
            for pile in 0..=MAX_PILE {
                all[spot.slot() * (MAX_PILE + 1) + pile] =
                    matchup.mix(spot, pile as f64, burn as f64);
            }
        }
        Mixes(all)
    }

    fn get(&self, spot: Spot, pile: f64) -> [f64; 3] {
        self.0[spot.slot() * (MAX_PILE + 1) + pile as usize]
    }
}

impl Bot {
    pub fn plan(
        self,
        game: &Game,
        me: usize,
        matchup: &Matchup,
        mixes: Option<&Mixes>,
        rng: &mut Rng,
    ) -> Plan {
        if !matches!(
            self,
            Bot::Picture | Bot::Snap | Bot::Nash | Bot::SnapRule | Bot::Table(_)
        ) {
            return if self.slaps_blind(game, me, matchup) {
                Plan::Blind
            } else {
                Plan::React
            };
        }
        let (top, under) = game.top_two();
        if top == 0 || game.cards(me) == 0 {
            return Plan::React;
        }
        let i_flip = game.flipper() == me;
        let left = game.challenge().map_or(0, |c| c.left);
        let spot = Spot {
            i_flip,
            left,
            top,
            under,
        };
        let pile = pile_points(game);
        if let Bot::Table(table) = self {
            return table.plan(game, me, pile);
        }
        if self == Bot::SnapRule {
            return snap_rule(spot, pile);
        }
        let (pile, burn) = (pile + game.burned_cards() as f64, game.burn() as f64);
        if self == Bot::Nash {
            let [react, picture, _] = mixes.expect("nash needs its mixes").get(spot, pile);
            let roll = rng.unit();
            return if roll <= react {
                Plan::React
            } else if roll <= react + picture {
                Plan::Picture
            } else {
                Plan::Blind
            };
        }
        let weights = spot.fresh_deck();
        let snap =
            matchup
                .solver
                .odds_if(spot, &weights, picture)
                .gain(pile, matchup.picture_edge, burn);
        let blind = matchup
            .solver
            .odds(spot, &weights)
            .gain(pile, matchup.edge, burn);
        if self == Bot::Snap && blind > snap.max(0.0) {
            Plan::Blind
        } else if snap > 0.0 {
            Plan::Picture
        } else {
            Plan::React
        }
    }

    /// Decide before the next card lands whether to slap it blind.
    fn slaps_blind(self, game: &Game, me: usize, matchup: &Matchup) -> bool {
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
            Bot::React | Bot::Picture | Bot::Snap | Bot::Nash | Bot::SnapRule | Bot::Table(_) => {
                false
            }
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

/// Never.
pub const NO: u8 = 99;

/// Points where a picture slap starts and where auto takes over.
/// Rows go by whose turn it is, the face card being answered, and then:
/// 0 to 5 for its first flip with a number, J, Q, K, A or nothing under it, 6 to 8 for flips 2 to 4.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub rows: [[[[u8; 2]; 9]; 4]; 2],
    /// With this many cards or fewer, never auto on your own Q, K or A.
    pub short: usize,
}

impl Table {
    /// Started from `pictures`, then trimmed to what `rows` showed is worth remembering.
    pub fn written() -> Self {
        let wait = [NO, NO];
        let pic = [0, NO];
        let auto = [NO, 0];
        let from = |points| [NO, points];
        let yours = [
            [auto, wait, auto, auto, auto, auto, wait, wait, wait],
            [from(5), pic, wait, pic, auto, wait, auto, wait, wait],
            [wait, pic, pic, wait, pic, wait, from(7), from(5), wait],
            [wait, pic, pic, pic, wait, wait, from(7), from(7), from(5)],
        ];
        let theirs = [
            [pic, wait, pic, pic, pic, pic, wait, wait, wait],
            [pic, pic, wait, pic, pic, pic, pic, wait, wait],
            [pic, pic, pic, wait, pic, pic, pic, wait, wait],
            [wait, pic, pic, pic, wait, wait, wait, wait, wait],
        ];
        Table {
            rows: [yours, theirs],
            short: 3,
        }
    }

    fn plan(&self, game: &Game, me: usize, pile: f64) -> Plan {
        let i_flip = game.flipper() == me;
        let ranks: Vec<Rank> = game.pile_ranks().collect();
        let Some(at) = ranks.iter().rposition(|&r| chances(r) > 0) else {
            return Plan::React;
        };
        let row = match (ranks.len() - 1 - at, at) {
            (0, 0) => 5,
            (0, _) => chances(ranks[at - 1]) as usize,
            (failed, _) => 5 + failed,
        };
        let [picture_at, auto_at] = self.rows[i_flip as usize][ranks[at] as usize - 11][row];
        let short = !i_flip && ranks[at] > 11 && game.cards(me) <= self.short;
        if pile >= auto_at as f64 && !short {
            Plan::Blind
        } else if pile >= picture_at as f64 {
            Plan::Picture
        } else {
            Plan::React
        }
    }
}

/// Short version of `pictures` against someone who only reacts.
fn snap_rule(spot: Spot, pile: f64) -> Plan {
    let Spot {
        i_flip,
        left,
        top,
        under,
    } = spot;
    let blind_at = match (picture(top) || picture(under), i_flip, left) {
        (false, ..) => rule(i_flip, left),
        (true, _, 0) => f64::INFINITY,
        (true, false, 1) => 0.0,
        _ if picture(top) && picture(under) => f64::INFINITY,
        (true, false, 2) => 5.0,
        (true, false, _) => 8.0,
        (true, true, 1) => 19.0,
        (true, true, 2) => 15.0,
        (true, true, 3) => 12.0,
        (true, true, _) => 9.0,
    };
    let their_flip_from = [0.0, 0.0, 3.0, 4.0, 0.0][left as usize];
    if pile >= blind_at {
        Plan::Blind
    } else if (picture(top) || picture(under)) && (i_flip || pile >= their_flip_from) {
        Plan::Picture
    } else {
        Plan::React
    }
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
            "picture" => Ok(Bot::Picture),
            "snap" => Ok(Bot::Snap),
            "table" => Ok(Bot::Table(Box::leak(Box::new(Table::written())))),
            "nash" => Ok(Bot::Nash),
            "snaprule" => Ok(Bot::SnapRule),
            "ev" => Ok(ev(Info::Top)),
            "count" => Ok(ev(Info::Pile)),
            "memory" => Ok(ev(Info::Perfect)),
            _ => Err(format!(
                "unknown bot {s}, try react, always, flat7, rule, cards, picture, snap, nash, snaprule, table, ev, count or memory"
            )),
        }
    }
}
