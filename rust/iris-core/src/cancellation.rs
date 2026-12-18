//! Optional cooperative host cancellation, independent of language work budgets.
use crate::HostError;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
#[derive(Clone, Debug, Default)]
pub struct ReadOptions {
    pub max_work: Option<u64>,
    pub cancellation: Option<CancellationToken>,
}

#[derive(Debug)]
pub(crate) struct Cancelled;
impl From<Cancelled> for crate::Failure {
    fn from(_: Cancelled) -> Self {
        crate::Failure::Host(HostError::Cancelled)
    }
}
#[derive(Default)]
pub(crate) struct Control {
    token: Option<CancellationToken>,
}
impl Control {
    pub fn new(options: &ReadOptions) -> Self {
        Self {
            token: options.cancellation.clone(),
        }
    }
    pub fn check(&self) -> Result<(), Cancelled> {
        if self
            .token
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            Err(Cancelled)
        } else {
            Ok(())
        }
    }
}
