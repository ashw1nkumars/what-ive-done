use clap::{Parser, Subcommand};
use wid::store::Store;
use wid::{actions, project, report};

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
    /// List recorded sessions.
    Sessions,
    /// Show every event of a session, in order.
    Timeline {
        /// Session id or a unique prefix.
        session: String,
    },
    /// Show tool calls of a session with duration and outcome.
    Actions {
        /// Session id or a unique prefix.
        session: String,
    },
    /// Per-tool counts, failure rate and duration percentiles.
    Stats {
        /// Limit to one session (id or unique prefix).
        session: Option<String>,
    },
}

fn main() {
    match Cli::parse().command {
        Command::Record => wid::record::run(&mut std::io::stdin()),
        command => {
            if let Err(e) = run(command) {
                eprintln!("wid: {e}");
                std::process::exit(1);
            }
        }
    }
}

fn run(command: Command) -> wid::Result<()> {
    match command {
        Command::Record => unreachable!("handled in main"),
        Command::Init { local } => init(local),
        Command::Sessions => {
            print!("{}", report::sessions(&open_store()?.sessions()?));
            Ok(())
        }
        Command::Timeline { session } => {
            let store = open_store()?;
            let events = store.session_events(&store.resolve_session(&session)?)?;
            print!("{}", report::timeline(&events));
            Ok(())
        }
        Command::Actions { session } => {
            let store = open_store()?;
            let events = store.session_events(&store.resolve_session(&session)?)?;
            print!("{}", report::actions(&actions::pair(&events)));
            Ok(())
        }
        Command::Stats { session } => {
            let store = open_store()?;
            let ids = match session {
                Some(key) => vec![store.resolve_session(&key)?],
                None => store.sessions()?.into_iter().map(|s| s.id).collect(),
            };
            let mut all = Vec::new();
            for id in ids {
                all.extend(actions::pair(&store.session_events(&id)?));
            }
            print!("{}", report::stats(&all));
            Ok(())
        }
    }
}

fn open_store() -> wid::Result<Store> {
    let dir = project::find_wid_dir(&std::env::current_dir()?)
        .ok_or("no .wid directory found here or above; run `wid init` first")?;
    Store::open(&dir.join(project::DB_NAME))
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
