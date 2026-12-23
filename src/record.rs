use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::event::Event;
use crate::project::{self, DB_NAME};
use crate::redact::Redactor;
use crate::store::Store;
use crate::{now_ms, Result};

/// Record one hook payload. Never fails outward: the recorder must not change
/// what the agent does, so problems go to `errors.log` instead.
pub fn run(input: &mut impl Read) {
    std::panic::set_hook(Box::new(|_| {}));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        let mut raw = String::new();
        input.read_to_string(&mut raw)?;
        record(&raw)
    }));
    let failure = match outcome {
        Ok(Ok(())) => return,
        Ok(Err(e)) => e.to_string(),
        Err(_) => "internal panic".to_string(),
    };
    if let Some(dir) = project::locate_for_hook(None) {
        log_error(&dir, &failure);
    }
}

fn record(raw: &str) -> Result<()> {
    let mut value: Value = serde_json::from_str(raw)?;
    let cwd = value.get("cwd").and_then(Value::as_str);
    let Some(dir) = project::locate_for_hook(cwd) else {
        // Not an initialised project: nothing to record into.
        return Ok(());
    };
    // A broken config must not switch redaction off: fall back to the built-ins.
    let redactor = Redactor::from_config(&dir.join("config.toml")).unwrap_or_else(|e| {
        log_error(&dir, &format!("config.toml ignored: {e}"));
        Redactor::builtin()
    });
    redactor.apply(&mut value);
    let stored = Event::from_value(value, receive_ms())
        .and_then(|event| Store::open(&dir.join(DB_NAME))?.insert(&event));
    if let Err(e) = stored {
        log_error(&dir, &e.to_string());
    }
    Ok(())
}

/// `WID_RECORD_TS_MS` overrides the receive time. It exists so the synthetic
/// session generator can lay events out over a realistic span; hooks never set it.
fn receive_ms() -> i64 {
    std::env::var("WID_RECORD_TS_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(now_ms)
}

fn log_error(dir: &Path, message: &str) {
    use std::io::Write;
    let line = format!("{} {}\n", now_ms(), message.replace('\n', " "));
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("errors.log"))
    {
        let _ = f.write_all(line.as_bytes());
    }
}
