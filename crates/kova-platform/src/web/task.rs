use std::{
    error::Error,
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use futures_util::{
    StreamExt,
    future::{self, Abortable},
    stream::FuturesUnordered,
};
use tokio::sync::oneshot::{self, Receiver};

#[derive(Debug)]
pub struct JoinError;

impl JoinError {
    pub fn is_cancelled(&self) -> bool {
        true
    }
}

impl fmt::Display for JoinError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the task was stopped")
    }
}

impl Error for JoinError {}

#[derive(Clone, Debug)]
pub struct AbortHandle(future::AbortHandle);

impl AbortHandle {
    pub fn abort(&self) {
        self.0.abort();
    }
}

#[derive(Debug)]
pub struct JoinHandle<T> {
    result: Receiver<T>,
    abort: AbortHandle,
}

impl<T> JoinHandle<T> {
    pub fn abort(&self) {
        self.abort.abort();
    }

    pub fn abort_handle(&self) -> AbortHandle {
        self.abort.clone()
    }

    pub fn is_finished(&self) -> bool {
        self.abort.0.is_aborted() || self.result.is_terminated() || !self.result.is_empty()
    }
}

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, JoinError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.result)
            .poll(context)
            .map_err(|_| JoinError)
    }
}

pub fn spawn<T: 'static>(work: impl Future<Output = T> + 'static) -> JoinHandle<T> {
    let (finished, result) = oneshot::channel();
    let (abort, registration) = future::AbortHandle::new_pair();
    let work = Abortable::new(work, registration);
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(value) = work.await {
            let _ = finished.send(value);
        }
    });
    JoinHandle {
        result,
        abort: AbortHandle(abort),
    }
}

/// A page has one thread, so this runs there, after what is already waiting.
pub fn spawn_blocking<T: 'static>(work: impl FnOnce() -> T + 'static) -> JoinHandle<T> {
    spawn(async move {
        super::time::sleep(std::time::Duration::ZERO).await;
        work()
    })
}

pub struct JoinSet<T>(FuturesUnordered<JoinHandle<T>>);

impl<T: 'static> JoinSet<T> {
    pub fn new() -> Self {
        Self(FuturesUnordered::new())
    }

    pub fn spawn(&mut self, work: impl Future<Output = T> + 'static) -> AbortHandle {
        let task = spawn(work);
        let abort = task.abort_handle();
        self.0.push(task);
        abort
    }

    pub async fn join_next(&mut self) -> Option<Result<T, JoinError>> {
        self.0.next().await
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<T: 'static> Default for JoinSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for JoinSet<T> {
    fn drop(&mut self) {
        self.0.iter().for_each(JoinHandle::abort);
    }
}
