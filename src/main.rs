mod bot;
mod game;
mod odds;
mod report;
mod rng;
mod sim;
#[cfg(test)]
mod tests;

use bot::{Bot, Speed};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(about = "Egyptian Rat Screw engine, bots and slap math")]
struct Cli {
    #[arg(long, default_value_t = 1, global = true)]
    seed: u64,
    /// Cards burned for a wrong slap
    #[arg(long, default_value_t = 1, global = true)]
    burn: usize,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Pile sizes where slapping blind starts to pay
    Table {
        /// How many ms faster you react than they do. Negative if you're slower
        #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
        faster: f64,
    },
    /// When to slap on any J, Q or K before you can tell which one it is
    Pictures {
        /// ms to see that it's a picture. A full reaction is 400
        #[arg(long, default_value_t = 300.0)]
        ms: f64,
    },
    /// Change one row of the slap table at a time and see what it does to the win rate
    Rows {
        /// Rows for their face card instead of yours
        #[arg(long)]
        theirs: bool,
        #[arg(long, default_value_t = 600_000)]
        games: u64,
    },
    /// Win rate of bot A against bot B
    Duel {
        a: Bot,
        b: Bot,
        #[arg(long, default_value_t = 400.0)]
        ms_a: f64,
        #[arg(long, default_value_t = 400.0)]
        ms_b: f64,
        /// How many ms faster both of you see that it's a picture than which one
        #[arg(long, default_value_t = 100.0)]
        picture_gain: f64,
        #[arg(long, default_value_t = 1_000_000)]
        games: u64,
    },
    /// Every bot against every bot at equal speed
    Matrix {
        #[arg(long, default_value_t = 1_000_000)]
        games: u64,
    },
    /// Scale the cost of a miss up and down to see if the math picked the right spot
    Sweep {
        #[arg(long, default_value_t = 1_000_000)]
        games: u64,
    },
    /// Compare the solver with what happens in real games
    Check {
        #[arg(long, default_value_t = 1_000_000)]
        games: u64,
    },
    /// Fit what each card in your hand is worth
    Values {
        /// Who plays both sides
        #[arg(default_value = "react")]
        bot: Bot,
        #[arg(long, default_value_t = 1_000_000)]
        games: u64,
    },
    /// Print one game
    Watch { a: Bot, b: Bot },
}

fn main() {
    let Cli {
        seed,
        burn,
        command,
    } = Cli::parse();
    match command {
        Command::Table { faster } => report::table(faster, burn),
        Command::Duel {
            a,
            b,
            ms_a,
            ms_b,
            picture_gain,
            games,
        } => report::duel(
            (
                a,
                Speed {
                    mean: ms_a,
                    picture: ms_a - picture_gain,
                },
            ),
            (
                b,
                Speed {
                    mean: ms_b,
                    picture: ms_b - picture_gain,
                },
            ),
            burn,
            games,
            seed,
        ),
        Command::Pictures { ms } => report::pictures(ms, burn),
        Command::Rows { theirs, games } => report::rows(theirs, burn, games, seed),
        Command::Matrix { games } => report::matrix(burn, games, seed),
        Command::Sweep { games } => report::sweep(burn, games, seed),
        Command::Check { games } => report::check(burn, games, seed),
        Command::Values { bot, games } => report::values(bot, burn, games, seed),
        Command::Watch { a, b } => report::watch(a, b, burn, seed),
    }
}
