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
/// The limits a caller puts on one operation. The default has none.
///
/// Later versions can add options, so start from the default and set the
/// ones you need:
///
/// ```
/// use gecode_iris_core::{CancellationToken, ReadOptions};
/// let token = CancellationToken::default();
/// let options = ReadOptions::default()
///     .max_work(1_000_000)
///     .cancellation(token.clone());
/// assert_eq!(options.max_work, Some(1_000_000));
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct ReadOptions {
    /// The most work units the operation may charge, or `None` for no limit.
    /// A spent budget fails with [`HostError::ResourceLimit`].
    pub max_work: Option<u64>,
    /// The token that cancels the operation, which then fails with
    /// [`HostError::Cancelled`].
    pub cancellation: Option<CancellationToken>,
}
impl ReadOptions {
    /// Stop after `units` work units.
    #[must_use]
    pub fn max_work(mut self, units: u64) -> Self {
        self.max_work = Some(units);
        self
    }
    /// Stop when `token` is cancelled.
    #[must_use]
    pub fn cancellation(mut self, token: CancellationToken) -> Self {
        self.cancellation = Some(token);
        self
    }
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
    /// How often units were charged.
    #[cfg(test)]
    pub charges: u64,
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
            #[cfg(test)]
            charges: 0,
        }
    }
    /// Charge one unit, failing when cancelled or when the budget is spent.
    pub fn charge(&mut self) -> Result<(), Failure> {
        self.charge_units(1)
    }
    /// Charge `units` at once, failing when cancelled or when fewer are left.
    pub fn charge_units(&mut self, units: u64) -> Result<(), Failure> {
        self.control.check()?;
        if let Some(remaining) = &mut self.remaining {
            *remaining = remaining
                .checked_sub(units)
                .ok_or(HostError::ResourceLimit)?;
        }
        self.used += units;
        #[cfg(test)]
        {
            self.charges += 1;
        }
        Ok(())
    }
    pub fn used(&self) -> u64 {
        self.used
    }
}
