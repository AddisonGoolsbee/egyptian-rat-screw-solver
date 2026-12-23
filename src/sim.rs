use crate::bot::{Bot, Matchup, Mixes, Plan, Speed};
use crate::game::{Event, Game, Rank, picture};
use crate::rng::Rng;

/// Games this long are thrown out as draws.
const MAX_FLIPS: usize = 20_000;

pub struct Player {
    pub bot: Bot,
    pub speed: Speed,
    pub matchup: Matchup,
    pub mixes: Option<Mixes>,
}

pub fn pair(a: (Bot, Speed), b: (Bot, Speed), burn: usize) -> [Player; 2] {
    let player = |me: (Bot, Speed), them: (Bot, Speed)| {
        let matchup = Matchup::new(me.1, them.1);
        Player {
            bot: me.0,
            speed: me.1,
            mixes: (me.0 == Bot::Nash).then(|| Mixes::new(&matchup, burn)),
            matchup,
        }
    };
    [player(a, b), player(b, a)]
}

/// One card: everyone picks a plan, it lands, hands come down.
pub fn step(
    game: &mut Game,
    players: &[Player],
    rng: &mut Rng,
) -> (Rank, Vec<(usize, Plan)>, Event) {
    let plans: Vec<Plan> = players
        .iter()
        .enumerate()
        .map(|(i, p)| p.bot.plan(game, i, &p.matchup, p.mixes.as_ref(), rng))
        .collect();
    let card = game.flip();
    let real = game.slappable();
    let mut slaps: Vec<(f64, usize, Plan)> = vec![];
    for (i, (player, plan)) in players.iter().zip(plans).enumerate() {
        let time = match plan {
            Plan::Blind => player.speed.blind(rng),
            Plan::Picture if picture(card) => player.speed.picture(rng),
            _ if real => player.speed.react(rng),
            _ => continue,
        };
        slaps.push((time, i, plan));
    }
    slaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let order: Vec<usize> = slaps.iter().map(|s| s.1).collect();
    let event = game.resolve(&order);
    (card, slaps.into_iter().map(|s| (s.1, s.2)).collect(), event)
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Tally {
    pub wins: u64,
    pub losses: u64,
    pub draws: u64,
    pub flips: u64,
}

impl Tally {
    pub fn rate(self) -> f64 {
        self.wins as f64 / (self.wins + self.losses) as f64
    }

    /// Half width of the 95% interval.
    pub fn error(self) -> f64 {
        let p = self.rate();
        1.96 * (p * (1.0 - p) / (self.wins + self.losses) as f64).sqrt()
    }
}

/// Split `games` over every core and collect what `work(first_game, count)` returns.
pub fn spread<T: Send>(games: u64, work: impl Fn(u64, u64) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let each = games.div_ceil(threads);
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let work = &work;
                s.spawn(move || work(t * each, each))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

pub fn game_rng(seed: u64, game: u64) -> Rng {
    Rng::new(Rng::new(seed ^ game.wrapping_mul(0xD6E8_FEB8_6659_FD93)).next())
}

/// First player's record. Who leads alternates.
pub fn duel(players: &[Player; 2], burn: usize, games: u64, seed: u64) -> Tally {
    let parts = spread(games, |first, count| {
        let mut tally = Tally::default();
        for g in first..first + count {
            let mut rng = game_rng(seed, g);
            let mut game = Game::deal(2, burn, &mut rng);
            if g % 2 == 1 {
                game.lead(1);
            }
            let mut flips = 0;
            while game.winner().is_none() && flips < MAX_FLIPS {
                step(&mut game, players, &mut rng);
                flips += 1;
            }
            tally.flips += flips as u64;
            match game.winner() {
                Some(0) => tally.wins += 1,
                Some(_) => tally.losses += 1,
                None => tally.draws += 1,
            }
        }
        tally
    });
    parts.into_iter().fold(Tally::default(), |a, b| Tally {
        wins: a.wins + b.wins,
        losses: a.losses + b.losses,
        draws: a.draws + b.draws,
        flips: a.flips + b.flips,
    })
}
