use clap::{Parser, Subcommand};
use std::io::Write;
use wid::store::Store;
use wid::{actions, doctor, export, project, report, serve};

/// A flight recorder for Claude Code hook events.
#[derive(Parser)]
#[command(name = "wid", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, clap::ValueEnum)]
enum Format {
    Jsonl,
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
    /// Write events to stdout.
    Export {
        /// Limit to one session (id or unique prefix).
        #[arg(long)]
        session: Option<String>,
        #[arg(long, value_enum, default_value = "jsonl")]
        format: Format,
    },
    /// Serve a read-only timeline at http://127.0.0.1:<port>.
    Serve {
        /// Port to listen on; 0 picks a free one.
        #[arg(long, default_value_t = 7878)]
        port: u16,
    },
    /// Check that the database, hook config and binary path agree.
    Doctor,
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
        Command::Export { session, format } => {
            let store = open_store()?;
            let id = session.map(|k| store.resolve_session(&k)).transpose()?;
            let events = store.events(id.as_deref())?;
            match format {
                Format::Jsonl => print_stdout(&export::jsonl(&events)),
            }
        }
        Command::Serve { port } => {
            let db = data_dir()?.join(project::DB_NAME);
            serve::run(&db, port, |port| {
                println!("serving http://127.0.0.1:{port} (read-only, ctrl-c to stop)");
                let _ = std::io::stdout().flush();
            })
        }
        Command::Doctor => {
            let exe = std::env::current_exe()?;
            let mut failed = false;
            for f in doctor::check(&data_dir()?, &exe) {
                let tag = match f.level {
                    doctor::Level::Ok => "ok  ",
                    doctor::Level::Warn => "warn",
                    doctor::Level::Fail => {
                        failed = true;
                        "FAIL"
                    }
                };
                println!("{tag}  {}", f.message);
            }
            if failed {
                std::process::exit(1);
            }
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

fn data_dir() -> wid::Result<std::path::PathBuf> {
    Ok(project::find_wid_dir(&std::env::current_dir()?)
        .ok_or("no .wid directory found here or above; run `wid init` first")?)
}

fn open_store() -> wid::Result<Store> {
    Store::open(&data_dir()?.join(project::DB_NAME))
}

/// Print without panicking when the reader closes the pipe early (`| head`).
fn print_stdout(text: &str) -> wid::Result<()> {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
        _ => Ok(()),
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
