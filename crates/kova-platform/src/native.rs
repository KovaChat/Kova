pub mod task {
    pub use tokio::task::{AbortHandle, JoinError, JoinHandle, JoinSet, spawn, spawn_blocking};
}

pub mod time {
    pub use tokio::time::{
        Duration, Instant, error::Elapsed, interval, sleep, sleep_until, timeout, timeout_at,
    };
}

pub mod clock {
    pub use std::time::{Instant, SystemTime, UNIX_EPOCH};
}

pub mod fs {
    use std::path::Path;

    pub use std::fs::*;

    pub fn is_file(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_file()
    }

    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_dir()
    }
}

pub mod async_fs {
    pub use tokio::fs::*;
}

pub mod runtime {
    pub use tokio::runtime::{Handle, Runtime};

    pub fn start(name: &str, threads: usize, stack_bytes: usize) -> std::io::Result<Runtime> {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(threads)
            .thread_name(name)
            .thread_stack_size(stack_bytes)
            .enable_all()
            .build()
    }
}
