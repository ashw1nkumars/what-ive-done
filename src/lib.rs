pub mod actions;
pub mod event;
pub mod init;
pub mod project;
pub mod record;
pub mod redact;
pub mod report;
pub mod store;
pub mod timefmt;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
