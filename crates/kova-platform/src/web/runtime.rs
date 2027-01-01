use std::{future::Future, io};

use super::task::{self, JoinHandle};

/// A page brings its own event loop, so there is nothing to keep.
#[derive(Clone, Debug)]
pub struct Handle;

pub type Runtime = Handle;

#[derive(Debug)]
pub struct TryCurrentError;

pub fn start(_: &str, _: usize, _: usize) -> io::Result<Runtime> {
    Ok(Handle)
}

impl Handle {
    pub fn try_current() -> Result<Self, TryCurrentError> {
        Ok(Self)
    }

    pub fn handle(&self) -> &Self {
        self
    }

    pub fn spawn<T: 'static>(&self, work: impl Future<Output = T> + 'static) -> JoinHandle<T> {
        task::spawn(work)
    }
}
