use log::{LevelFilter, Log, Metadata, Record};

const VARIABLE: &str = "KOVA_LOG";

struct StandardError;

static OUTPUT: StandardError = StandardError;

impl Log for StandardError {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

pub fn start() {
    let level = std::env::var(VARIABLE)
        .ok()
        .and_then(|level| level.parse::<LevelFilter>().ok());
    if let Some(level) = level
        && log::set_logger(&OUTPUT).is_ok()
    {
        log::set_max_level(level);
    }
}
