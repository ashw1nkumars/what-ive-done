use clap::{Parser, Subcommand};

/// A flight recorder for Claude Code hook events.
#[derive(Parser)]
#[command(name = "wid", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read one hook payload on stdin and store it. Always exits 0.
    Record,
}

fn main() {
    match Cli::parse().command {
        Command::Record => wid::record::run(&mut std::io::stdin()),
    }
}
