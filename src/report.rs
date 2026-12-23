use crate::bot::{Bot, Info, Matchup, NO, Plan, Speed, Table};
use crate::game::{Event, Game, chances, name, picture};
use crate::odds::{Odds, Spot, points};
use crate::rng::Rng;
use crate::sim::{self, pair, spread};

const EVEN: Speed = Speed {
    mean: 400.0,
    picture: 300.0,
};

/// The top cards you'd typically see: a face card just played, or a number after a failed chance.
fn typical(label_rank: u8, i_flip: bool, left: u8) -> Spot {
    let top = if left == chances(label_rank) {
        label_rank
    } else {
        7
    };
    Spot {
        i_flip,
        left,
        top,
        under: if top == 7 { 8 } else { 7 },
    }
}

pub fn table(faster: f64, burn: usize) {
    let matchup = Matchup::new(
        EVEN,
        Speed {
            mean: EVEN.mean + faster,
            picture: EVEN.picture + faster,
        },
    );
    let odds = |i_flip, left, rank| {
        let spot = typical(rank, i_flip, left);
        matchup.solver.odds(spot, &spot.fresh_deck())
    };
    let show = |o: Odds| o.breakeven(matchup.edge, burn as f64).max(0.0);
    println!(
        "blind beats reacting by {:.1} points per 100 real slaps\n",
        matchup.edge * 100.0
    );
    println!(
        "J 6, Q 3, K 2, A 2, numbers 0. Slap the next card blind when the pile, that face card"
    );
    println!("included, has more points than this\n");
    println!(
        "{:<22}{:>12}{:>12}{:>12}{:>12}",
        "", "their face", "your face", "miss cost", "miss cost"
    );
    println!(
        "{:<22}{:>12}{:>12}{:>12}{:>12}",
        "", "(you flip)", "(they flip)", "theirs", "yours"
    );
    for (label, rank, left) in [
        ("J just played", 11, 1),
        ("Q just played", 12, 2),
        ("K just played", 13, 3),
        ("A just played", 14, 4),
        ("number, 1 left", 14, 1),
        ("number, 2 left", 14, 2),
        ("number, 3 left", 14, 3),
    ] {
        let (theirs, yours) = (odds(true, left, rank), odds(false, left, rank));
        println!(
            "{label:<22}{:>12.1}{:>12.1}{:>12.3}{:>12.3}",
            show(theirs),
            show(yours),
            theirs.lost / (1.0 - theirs.hit),
            yours.lost / (1.0 - yours.hit)
        );
    }
    println!("\nno face card out: never, the pile is worth nothing");
    println!("miss cost: chance you never see the burned card again, given the slap was wrong");
    println!("\nchance the player who laid it wins the pile, before the next flip");
    for rank in 11..=14 {
        let spot = typical(rank, false, chances(rank));
        println!("  {} {:.1}%", name(rank), matchup.solver.win(spot) * 100.0);
    }
}

/// The plan at every pile size, against someone who only reacts and against someone just as good.
pub fn pictures(ms: f64, burn: usize) {
    let speed = Speed {
        picture: ms,
        ..EVEN
    };
    let matchup = Matchup::new(speed, speed);
    let burn = burn as f64;
    println!(
        "first on a real slap, against a reaction: picture {:.0}%, blind {:.0}%",
        matchup.race[1][0] * 100.0,
        matchup.race[2][0] * 100.0
    );
    println!("wait = react, pic = slap on any J Q K, blind = slap with the card, a/b = mix them");
    println!("numbers are points in the pile, top cards included");
    for (title, smart) in [
        ("they only react", false),
        ("they play as well as you", true),
    ] {
        println!(
            "\n{title}\n\n{:<14}{:>5}  {:<44}they flip",
            "top on under", "left", "you flip"
        );
        let plan = |spot: Spot, pile: f64| {
            if smart {
                return matchup.mix(spot, pile, burn);
            }
            let game = matchup.solver.standoff(spot, pile, burn, &matchup.race);
            let best = (0..3)
                .rev()
                .max_by(|&a, &b| game[a][0].total_cmp(&game[b][0]))
                .unwrap();
            std::array::from_fn(|i| (i == best) as u8 as f64)
        };
        let ranges = |spot: Spot| {
            let least = (points(spot.top) + points(spot.under)) as usize;
            let mut out: Vec<(usize, String)> = vec![];
            for pile in least..=30 {
                let mix = plan(spot, pile as f64);
                let names: Vec<&str> = ["wait", "pic", "blind"]
                    .into_iter()
                    .zip(mix)
                    .filter(|m| m.1 > 0.01)
                    .map(|m| m.0)
                    .collect();
                let label = names.join("/");
                if out.last().is_none_or(|o| o.1 != label) {
                    out.push((pile, label));
                }
            }
            out.iter()
                .map(|(from, label)| format!("{from}+ {label}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let row = |top, under, left| {
            let spot = |i_flip| Spot {
                i_flip,
                left,
                top,
                under,
            };
            println!(
                "{:<14}{left:>5}  {:<44}{}",
                format!("{} on {}", name(top), name(under)),
                ranges(spot(true)),
                ranges(spot(false))
            );
        };
        for top in 11..=14 {
            for under in [7, 11, 12, 13, 14].into_iter().filter(|&u| u != top) {
                row(top, under, chances(top));
            }
        }
        for under in 12..=14 {
            row(7, under, chances(under) - 1);
        }
        for left in 1..=3 {
            row(7, 8, left);
        }
    }
}

/// Win % against `react` for the written table with one row swapped, minus the table as written.
pub fn rows(theirs: bool, burn: usize, games: u64, seed: u64) {
    let play = |table: Table| {
        let bot = Bot::Table(Box::leak(Box::new(table)));
        sim::duel(
            &pair((bot, EVEN), (Bot::React, EVEN), burn),
            burn,
            games,
            seed,
        )
    };
    let base = play(Table::written());
    println!(
        "table as written wins {:.2}% +- {:.2}\n",
        base.rate() * 100.0,
        base.error() * 100.0
    );
    let side = theirs as usize;
    for rank in 11..=14u8 {
        for row in 0..9 {
            let written = Table::written().rows[side][rank as usize - 11][row];
            if row == chances(rank) as usize || row > 4 + chances(rank) as usize && row > 5 {
                continue;
            }
            let label = match row {
                0 => "on a number".to_string(),
                5 => "alone".to_string(),
                1..=4 => format!("on {}", name(10 + row as u8)),
                _ => format!("flip {}", row - 4),
            };
            print!(
                "{} {label:<12} [{:>2} {:>2}]",
                name(rank),
                written[0],
                written[1]
            );
            let mut tries = vec![[NO, NO], [NO, 0]];
            for auto in [4, 6, 8, 10, 12, 15, 19] {
                tries.push([NO, auto]);
            }
            if row != 7 && row != 8 && !(rank == 14 && (row == 0 || row >= 5)) {
                tries.extend([NO, 5, 8, 12, 16, 20].map(|auto| [0, auto]));
            }
            for change in tries {
                let mut table = Table::written();
                table.rows[side][rank as usize - 11][row] = change;
                let t = play(table);
                let what = match change {
                    [NO, NO] => "wait".to_string(),
                    [NO, 0] => "auto".to_string(),
                    [NO, a] => format!("wait/{a}"),
                    [_, NO] => "pic".to_string(),
                    [_, a] => format!("pic/{a}"),
                };
                print!("  {what} {:+.2}", (t.rate() - base.rate()) * 100.0);
            }
            println!();
        }
    }
}

pub fn duel(a: (Bot, Speed), b: (Bot, Speed), burn: usize, games: u64, seed: u64) {
    let t = sim::duel(&pair(a, b, burn), burn, games, seed);
    println!(
        "A wins {:.2}% +- {:.2} over {} games, {:.0} flips each, {} draws",
        t.rate() * 100.0,
        t.error() * 100.0,
        t.wins + t.losses + t.draws,
        t.flips as f64 / (t.wins + t.losses + t.draws) as f64,
        t.draws
    );
}

pub fn matrix(burn: usize, games: u64, seed: u64) {
    let bots = [
        "react", "always", "cards", "flat8", "rule", "ev", "count", "memory",
    ];
    println!("row's win % against column, equal speed\n");
    print!("{:<8}", "");
    bots.iter().for_each(|b| print!("{b:>8}"));
    println!();
    for a in bots {
        print!("{a:<8}");
        for b in bots {
            let players = pair((a.parse().unwrap(), EVEN), (b.parse().unwrap(), EVEN), burn);
            print!(
                "{:>8.2}",
                sim::duel(&players, burn, games, seed).rate() * 100.0
            );
        }
        println!();
    }
}

pub fn sweep(burn: usize, games: u64, seed: u64) {
    println!("caution 1 is the solver's own threshold, higher waits for bigger piles\n");
    println!(
        "{:>8}{:>12}{:>12}{:>8}",
        "caution", "vs react", "vs ev", "+-"
    );
    for caution in [0.0, 0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0, 4.0] {
        let me = (
            Bot::Ev {
                info: Info::Top,
                caution,
            },
            EVEN,
        );
        let against = |b| sim::duel(&pair(me, (b, EVEN), burn), burn, games, seed);
        let (react, ev) = (
            against(Bot::React),
            against(Bot::Ev {
                info: Info::Top,
                caution: 1.0,
            }),
        );
        println!(
            "{caution:>8.2}{:>12.2}{:>12.2}{:>8.2}",
            react.rate() * 100.0,
            ev.rate() * 100.0,
            react.error() * 100.0
        );
    }
}

#[derive(Clone, Copy, Default)]
struct Seen {
    n: f64,
    predicted: f64,
    won: f64,
}

type Part = ([[Seen; 5]; 2], [Seen; 2]);

pub fn check(burn: usize, games: u64, seed: u64) {
    let players = pair((Bot::React, EVEN), (Bot::React, EVEN), burn);
    let solver = &players[0].matchup.solver;
    let parts: Vec<Part> = spread(games, |first, count| {
        let mut chance = [[Seen::default(); 5]; 2];
        let mut hits = [Seen::default(); 2];
        for g in first..first + count {
            let mut rng = sim::game_rng(seed, g);
            let mut game = Game::deal(2, burn, &mut rng);
            let mut spots = vec![];
            while game.winner().is_none() {
                let (top, under) = game.top_two();
                let recycled = game.remembered_top(game.flipper()).is_some();
                let (card, _, event) = sim::step(&mut game, &players, &mut rng);
                if under > 0 {
                    let deck = Spot {
                        i_flip: false,
                        left: 0,
                        top,
                        under,
                    }
                    .fresh_deck();
                    let hit = &mut hits[recycled as usize];
                    hit.n += 1.0;
                    hit.predicted +=
                        (deck[top as usize] + deck[under as usize]) / deck.iter().sum::<f64>();
                    hit.won += (card == top || card == under) as u8 as f64;
                }
                match event {
                    Event::Continue => {
                        let (top, under) = game.top_two();
                        let left = game.challenge().map_or(0, |c| c.left);
                        spots.push((
                            Spot {
                                i_flip: game.flipper() == 0,
                                left,
                                top,
                                under,
                            },
                            left == chances(top),
                        ));
                    }
                    Event::Slapped(p) | Event::Challenge(p) => {
                        for (spot, _) in spots.drain(..).filter(|s| s.1) {
                            let s = &mut chance[spot.i_flip as usize][spot.left as usize];
                            s.n += 1.0;
                            s.predicted += solver.win(spot);
                            s.won += (p == 0) as u8 as f64;
                        }
                    }
                }
            }
        }
        (chance, hits)
    });
    let sum = |pick: &dyn Fn(&Part) -> Seen| {
        parts.iter().map(pick).fold(Seen::default(), |a, b| Seen {
            n: a.n + b.n,
            predicted: a.predicted + b.predicted,
            won: a.won + b.won,
        })
    };
    println!("chance player 0 wins the pile\n");
    println!("{:<24}{:>10}{:>10}{:>12}", "", "solver", "games", "samples");
    for (left, card) in ["number", "J", "Q", "K", "A"].into_iter().enumerate() {
        for (i_flip, who) in ["player 0 laid", "player 1 laid"].into_iter().enumerate() {
            let s = sum(&|p| p.0[i_flip][left]);
            println!(
                "{:<24}{:>9.1}%{:>9.1}%{:>12}",
                format!("{who} {card}"),
                s.predicted / s.n * 100.0,
                s.won / s.n * 100.0,
                s.n
            );
        }
    }
    println!("\nchance the next card is a slap, two or more cards down\n");
    for (i, who) in ["never seen before", "recycled"].into_iter().enumerate() {
        let s = sum(&|p| p.1[i]);
        println!(
            "{who:<24}{:>9.2}%{:>9.2}%{:>12}",
            s.predicted / s.n * 100.0,
            s.won / s.n * 100.0,
            s.n
        );
    }
}

/// Least squares of winning the game on how many numbers, J, Q, K and A you hold when a pile starts.
pub fn values(bot: Bot, burn: usize, games: u64, seed: u64) {
    const N: usize = 6;
    let players = pair((bot, EVEN), (bot, EVEN), burn);
    let parts = spread(games, |first, count| {
        let mut sums = [[0.0f64; N + 1]; N];
        for g in first..first + count {
            let mut rng = sim::game_rng(seed, g);
            let mut game = Game::deal(2, burn, &mut rng);
            let mut rows = vec![];
            while game.winner().is_none() {
                if game.pile_size() == 0 {
                    let mut row = [0.0; N + 1];
                    row[N - 1] = 1.0;
                    game.hand_ranks(0)
                        .for_each(|r| row[chances(r) as usize] += 1.0);
                    rows.push(row);
                }
                sim::step(&mut game, &players, &mut rng);
            }
            for mut row in rows {
                row[N] = (game.winner() == Some(0)) as u8 as f64;
                for i in 0..N {
                    for j in 0..=N {
                        sums[i][j] += row[i] * row[j];
                    }
                }
            }
        }
        sums
    });
    let mut m = [[0.0; N + 1]; N];
    for part in parts {
        for i in 0..N {
            for j in 0..=N {
                m[i][j] += part[i][j];
            }
        }
    }
    for i in 0..N {
        let pivot = m[i][i];
        m[i].iter_mut().for_each(|x| *x /= pivot);
        for k in (0..N).filter(|&k| k != i) {
            let f = m[k][i];
            let row = m[i];
            m[k].iter_mut().zip(row).for_each(|(x, y)| *x -= f * y);
        }
    }
    let worth: Vec<f64> = m.iter().map(|row| row[N]).collect();
    let mean = (worth[0] * 36.0 + worth[1..5].iter().sum::<f64>() * 4.0) / 52.0;
    println!("win % added by holding one more, and the same in average cards\n");
    for (i, label) in ["2 to 10", "J", "Q", "K", "A"].into_iter().enumerate() {
        println!(
            "{label:<8}{:>7.2}%{:>8.2}",
            worth[i] * 100.0,
            worth[i] / mean
        );
    }
}

pub fn watch(a: Bot, b: Bot, burn: usize, seed: u64) {
    let players = pair((a, EVEN), (b, EVEN), burn);
    let mut rng = Rng::new(seed);
    let mut game = Game::deal(2, burn, &mut rng);
    while game.winner().is_none() {
        let flipper = game.flipper();
        let (card, slaps, event) = sim::step(&mut game, &players, &mut rng);
        let mut line = format!("{} flips {}", ["A", "B"][flipper], name(card));
        for (p, plan) in slaps {
            let how = match plan {
                Plan::Blind => " blind",
                Plan::Picture if picture(card) => " on the picture",
                _ => "",
            };
            line += &format!(", {} slaps{how}", ["A", "B"][p]);
        }
        match event {
            Event::Continue => {}
            Event::Slapped(p) | Event::Challenge(p) => {
                line += &format!(
                    ", {} takes it. A {} B {}",
                    ["A", "B"][p],
                    game.cards(0),
                    game.cards(1)
                );
            }
        }
        println!("{line}");
    }
}
