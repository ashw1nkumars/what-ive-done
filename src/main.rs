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
    /// Create the database and install the hooks in this project.
    Init {
        /// Write to .claude/settings.local.json instead of settings.json.
        #[arg(long)]
        local: bool,
    },
}

fn main() {
    match Cli::parse().command {
        Command::Record => wid::record::run(&mut std::io::stdin()),
        Command::Init { local } => {
            if let Err(e) = init(local) {
                eprintln!("wid: {e}");
                std::process::exit(1);
            }
        }
    }
}

fn init(local: bool) -> wid::Result<()> {
    let project = std::env::current_dir()?;
    let exe = std::env::current_exe()?;
    let out = wid::init::run(&project, local, &exe)?;
    let state = |changed| {
        if changed {
            "updated"
        } else {
            "already up to date"
        }
    };
    println!("database: .wid/events.db");
    println!(
        "settings: {} ({})",
        out.settings_path.display(),
        state(out.settings_changed)
    );
    println!("gitignore: .wid/ ({})", state(out.gitignore_changed));
    Ok(())
}
