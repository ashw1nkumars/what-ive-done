use clap::Parser;

/// A flight recorder for Claude Code hook events.
#[derive(Parser)]
#[command(name = "wid", version, about)]
struct Cli {}

fn main() {
    Cli::parse();
}
