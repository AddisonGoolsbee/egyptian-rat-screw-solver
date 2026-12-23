use crate::bot::Speed;
use crate::game::{Event, Game};
use crate::odds::equilibrium;
use crate::rng::Rng;
use crate::sim::{pair, step};

fn play(game: &mut Game, slaps: &[&[usize]]) -> Vec<Event> {
    slaps
        .iter()
        .map(|s| {
            game.flip();
            game.resolve(s)
        })
        .collect()
}

#[test]
fn jack_gives_one_chance() {
    let mut g = Game::rigged(&[&[11, 2, 3], &[5, 6]]);
    assert_eq!(
        play(&mut g, &[&[], &[]]),
        [Event::Continue, Event::Challenge(0)]
    );
    assert_eq!((g.cards(0), g.cards(1), g.flipper()), (4, 1, 0));
}

#[test]
fn queen_answered_by_king_turns_the_challenge() {
    let mut g = Game::rigged(&[&[12, 2, 3, 4, 5], &[5, 13, 6]]);
    play(&mut g, &[&[], &[], &[]]);
    let c = g.challenge().unwrap();
    assert_eq!((c.owner, c.left, g.flipper()), (1, 3, 0));
    assert_eq!(play(&mut g, &[&[], &[], &[]])[2], Event::Challenge(1));
}

#[test]
fn double_and_sandwich() {
    let mut g = Game::rigged(&[&[4, 9], &[4, 9]]);
    assert_eq!(play(&mut g, &[&[], &[1, 0]])[1], Event::Slapped(1));
    let mut g = Game::rigged(&[&[4, 4], &[9, 9]]);
    assert_eq!(play(&mut g, &[&[], &[], &[0]])[2], Event::Slapped(0));
}

#[test]
fn slap_beats_a_failed_last_chance() {
    let mut g = Game::rigged(&[&[5, 11, 2], &[3, 3, 7]]);
    assert_eq!(play(&mut g, &[&[], &[], &[], &[1]])[3], Event::Slapped(1));
}

#[test]
fn wrong_slap_burns_under_the_pile_and_never_makes_a_slap() {
    let mut g = Game::rigged(&[&[4, 9, 8], &[6, 9]]);
    play(&mut g, &[&[0]]);
    assert_eq!((g.cards(0), g.pile_size(), g.top_two()), (1, 2, (4, 0)));
}

#[test]
fn broke_player_can_slap_back_in_once() {
    let hands: [&[u8]; 2] = [&[4], &[6, 7, 7]];
    let mut g = Game::rigged(&hands);
    assert_eq!(play(&mut g, &[&[], &[], &[], &[0]])[3], Event::Slapped(0));
    let mut g = Game::rigged(&hands);
    assert_eq!(
        play(&mut g, &[&[], &[0], &[], &[0, 1]])[3],
        Event::Slapped(1)
    );
}

#[test]
fn everyone_burns_out_with_no_face_card_showing() {
    let mut g = Game::rigged(&[&[4, 13], &[6, 12]]);
    assert_eq!(play(&mut g, &[&[0], &[1]])[1], Event::Challenge(1));
    assert_eq!((g.cards(0), g.cards(1)), (0, 4));
}

#[test]
fn cards_are_never_lost() {
    let speeds = [
        Speed {
            mean: 350.0,
            picture: 300.0,
        },
        Speed {
            mean: 400.0,
            picture: 300.0,
        },
    ];
    let bots = [
        "always", "ev", "count", "memory", "rule", "flat8", "cards", "picture", "snap", "snaprule",
        "table", "nash", "react",
    ];
    for (seed, (a, b)) in bots
        .iter()
        .flat_map(|a| bots.iter().map(move |b| (a, b)))
        .enumerate()
    {
        let players = pair(
            (a.parse().unwrap(), speeds[0]),
            (b.parse().unwrap(), speeds[1]),
            1,
        );
        let mut rng = Rng::new(seed as u64);
        for _ in 0..50 {
            let mut g = Game::deal(2, 1, &mut rng);
            while g.winner().is_none() {
                step(&mut g, &players, &mut rng);
                assert_eq!(g.cards(0) + g.cards(1) + g.pile_size(), 52);
            }
        }
    }
}

#[test]
fn four_players_finish() {
    let mut rng = Rng::new(9);
    for _ in 0..200 {
        let mut g = Game::deal(4, 1, &mut rng);
        while g.winner().is_none() {
            g.flip();
            let mut order = [0, 1, 2, 3];
            rng.shuffle(&mut order);
            let n = if g.slappable() {
                4
            } else {
                (rng.next() % 8 == 0) as usize
            };
            g.resolve(&order[..n]);
            assert_eq!(
                (0..4).map(|p| g.cards(p)).sum::<usize>() + g.pile_size(),
                52
            );
        }
    }
}

#[test]
fn equilibrium_leaves_nothing_to_exploit() {
    let rps = equilibrium(&[[0.0, -1.0, 1.0], [1.0, 0.0, -1.0], [-1.0, 1.0, 0.0]]);
    rps.iter()
        .for_each(|w| assert!((w - 1.0 / 3.0).abs() < 1e-9));
    let mut rng = Rng::new(3);
    for _ in 0..10_000 {
        let game = [[0; 3]; 3].map(|row| row.map(|_| rng.normal()));
        let flipped = [0, 1, 2].map(|c| [0, 1, 2].map(|r| -game[r][c]));
        let (mine, theirs) = (equilibrium(&game), equilibrium(&flipped));
        let worst = (0..3)
            .map(|c| (0..3).map(|r| mine[r] * game[r][c]).sum::<f64>())
            .fold(f64::MAX, f64::min);
        let best = (0..3)
            .map(|r| (0..3).map(|c| theirs[c] * game[r][c]).sum::<f64>())
            .fold(f64::MIN, f64::max);
        assert!((worst - best).abs() < 1e-6);
    }
}
