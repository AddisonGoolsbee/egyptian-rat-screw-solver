use crate::rng::Rng;
use std::collections::VecDeque;

/// 2..=14, with 11 to 14 for J, Q, K, A. Suits never matter.
pub type Rank = u8;
pub const RANKS: std::ops::RangeInclusive<Rank> = 2..=14;

/// Cards the next player gets to answer with. 0 for number cards.
pub fn chances(rank: Rank) -> u8 {
    rank.saturating_sub(10)
}

/// Has a person on it. Aces don't.
pub fn picture(rank: Rank) -> bool {
    (11..=13).contains(&rank)
}

pub fn name(rank: Rank) -> char {
    b"??23456789TJQKA"[rank as usize] as char
}

#[derive(Clone, Copy, Debug)]
struct Card {
    rank: Rank,
    /// Has been face up before, so a player with perfect memory knows where it is.
    seen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Challenge {
    pub owner: usize,
    pub left: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Continue,
    Slapped(usize),
    Challenge(usize),
}

pub struct Game {
    hands: Vec<VecDeque<Card>>,
    pile: Vec<Card>,
    burned: Vec<Card>,
    /// Slapped wrong with no cards to pay. Out until the pile is taken.
    locked: Vec<bool>,
    challenge: Option<Challenge>,
    turn: usize,
    burn: usize,
}

impl Game {
    pub fn deal(players: usize, burn: usize, rng: &mut Rng) -> Self {
        assert!((2..=26).contains(&players));
        let mut deck: Vec<Card> = RANKS
            .flat_map(|rank| [Card { rank, seen: false }; 4])
            .collect();
        rng.shuffle(&mut deck);
        let mut hands = vec![VecDeque::with_capacity(52); players];
        for (i, card) in deck.into_iter().enumerate() {
            hands[i % players].push_back(card);
        }
        Game {
            hands,
            pile: Vec::with_capacity(52),
            burned: Vec::new(),
            locked: vec![false; players],
            challenge: None,
            turn: 0,
            burn,
        }
    }

    pub fn lead(&mut self, player: usize) {
        assert!(self.pile.is_empty());
        self.turn = player;
    }

    pub fn players(&self) -> usize {
        self.hands.len()
    }

    pub fn flipper(&self) -> usize {
        self.turn
    }

    pub fn challenge(&self) -> Option<Challenge> {
        self.challenge
    }

    pub fn cards(&self, player: usize) -> usize {
        self.hands[player].len()
    }

    /// Everything you would win right now, burned cards included.
    pub fn pile_size(&self) -> usize {
        self.pile.len() + self.burned.len()
    }

    pub fn burn(&self) -> usize {
        self.burn
    }

    pub fn can_slap(&self, player: usize) -> bool {
        !self.locked[player]
    }

    /// The top card and the one under it, 0 where there is none.
    pub fn top_two(&self) -> (Rank, Rank) {
        let at = |back: usize| {
            self.pile
                .len()
                .checked_sub(back)
                .map_or(0, |i| self.pile[i].rank)
        };
        (at(1), at(2))
    }

    pub fn pile_ranks(&self) -> impl Iterator<Item = Rank> + '_ {
        self.pile.iter().map(|c| c.rank)
    }

    pub fn burned_cards(&self) -> usize {
        self.burned.len()
    }

    /// Hidden from players. For measuring only.
    pub fn hand_ranks(&self, player: usize) -> impl Iterator<Item = Rank> + '_ {
        self.hands[player].iter().map(|c| c.rank)
    }

    /// A player's top card, if it has been face up before.
    pub fn remembered_top(&self, player: usize) -> Option<Rank> {
        self.hands[player]
            .front()
            .filter(|c| c.seen)
            .map(|c| c.rank)
    }

    /// How many of each rank have never been face up.
    pub fn never_seen(&self) -> [f64; 15] {
        let mut counts = [0.0; 15];
        for card in self
            .hands
            .iter()
            .flatten()
            .chain(&self.burned)
            .filter(|c| !c.seen)
        {
            counts[card.rank as usize] += 1.0;
        }
        counts
    }

    pub fn winner(&self) -> Option<usize> {
        self.hands.iter().position(|h| h.len() == 52)
    }

    /// Turn over the next card. Call `resolve` before the next flip.
    pub fn flip(&mut self) -> Rank {
        let mut card = self.hands[self.turn]
            .pop_front()
            .expect("flipper has cards");
        card.seen = true;
        self.pile.push(card);
        card.rank
    }

    /// Top card matches the one under it (double) or the one under that (sandwich).
    pub fn slappable(&self) -> bool {
        match self.pile.as_slice() {
            [.., a, b, c] => c.rank == b.rank || c.rank == a.rank,
            [a, b] => a.rank == b.rank,
            _ => false,
        }
    }

    /// Settle the card that just landed. `slaps` is who slapped, fastest first.
    pub fn resolve(&mut self, slaps: &[usize]) -> Event {
        if self.slappable() {
            if let Some(&player) = slaps.iter().find(|&&p| self.can_slap(p)) {
                self.take(player);
                return Event::Slapped(player);
            }
        } else {
            for &player in slaps {
                self.penalize(player);
            }
        }
        self.advance()
    }

    fn penalize(&mut self, player: usize) {
        for _ in 0..self.burn {
            match self.hands[player].pop_front() {
                Some(card) => self.burned.push(card),
                None => {
                    self.locked[player] = true;
                    return;
                }
            }
        }
    }

    fn advance(&mut self) -> Event {
        let flipper = self.turn;
        let left = chances(self.top_two().0);
        if left > 0 {
            self.challenge = Some(Challenge {
                owner: flipper,
                left,
            });
        } else if let Some(c) = &mut self.challenge {
            c.left -= 1;
            if c.left == 0 {
                let owner = c.owner;
                self.take(owner);
                return Event::Challenge(owner);
            }
            if !self.hands[flipper].is_empty() {
                return Event::Continue;
            }
        }
        let n = self.players();
        let owner = self.challenge.map(|c| c.owner);
        let next = (1..=n)
            .map(|i| (flipper + i) % n)
            .find(|&p| Some(p) != owner && !self.hands[p].is_empty());
        match (next, owner) {
            (Some(p), _) => {
                self.turn = p;
                Event::Continue
            }
            // Everyone else is broke. With no face card out, whoever laid the last card takes it.
            (None, owner) => {
                let player = owner.unwrap_or(flipper);
                self.take(player);
                Event::Challenge(player)
            }
        }
    }

    fn take(&mut self, player: usize) {
        let hand = &mut self.hands[player];
        hand.extend(self.burned.drain(..));
        hand.extend(self.pile.drain(..));
        self.locked.fill(false);
        self.challenge = None;
        self.turn = player;
    }
}

#[cfg(test)]
impl Game {
    pub fn rigged(hands: &[&[Rank]]) -> Self {
        Game {
            hands: hands
                .iter()
                .map(|h| h.iter().map(|&rank| Card { rank, seen: false }).collect())
                .collect(),
            pile: vec![],
            burned: vec![],
            locked: vec![false; hands.len()],
            challenge: None,
            turn: 0,
            burn: 1,
        }
    }
}
