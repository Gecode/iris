//! Optional cooperative host cancellation and the host's work budget.
use crate::{Failure, HostError};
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

/// The work budget and the host's cancellation of one operation, which
/// reading and any rendering it performs share.
pub(crate) struct Work {
    control: Control,
    remaining: Option<u64>,
    /// The units charged so far, counted with or without a budget.
    used: u64,
}
impl Work {
    pub fn new(options: &ReadOptions) -> Self {
        Self::resumed(options, 0)
    }
    /// The budget of `options` after `used` units an earlier stage of the
    /// operation charged.
    pub fn resumed(options: &ReadOptions, used: u64) -> Self {
        Self {
            control: Control::new(options),
            remaining: options.max_work.map(|work| work.saturating_sub(used)),
            used,
        }
    }
    /// Charge one unit, failing when cancelled or when the budget is spent.
    pub fn charge(&mut self) -> Result<(), Failure> {
        self.control.check()?;
        if let Some(remaining) = &mut self.remaining {
            if *remaining == 0 {
                return Err(HostError::ResourceLimit.into());
            }
            *remaining -= 1;
        }
        self.used += 1;
        Ok(())
    }
    pub fn used(&self) -> u64 {
        self.used
    }
}
