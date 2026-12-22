use serde::{Deserialize, Serialize};
use std::{
    num::NonZeroU16,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Policy {
    failures: NonZeroU16,
    cooldown_seconds: NonZeroU16,
}

pub(super) struct Breaker {
    policy: Policy,
    // ponytail: provider health is process-local. Use shared state if gateways need coordinated recovery.
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    failures: u16,
    generation: u64,
    retry_at: Option<Instant>,
    probing: bool,
}

#[derive(Clone, Serialize)]
pub struct CircuitStatus {
    pub state: &'static str,
    pub consecutive_failures: u16,
    pub retry_after_ms: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub probing: bool,
}

pub(super) struct Permit<'a> {
    breaker: &'a Breaker,
    generation: u64,
    probe: bool,
}

impl Breaker {
    pub(super) fn new(policy: Policy) -> Self {
        Self {
            policy,
            state: Mutex::default(),
        }
    }

    pub(super) fn enter(&self) -> Option<Permit<'_>> {
        let mut state = self.state.lock().unwrap();
        let probe = state.retry_at.is_some();
        if probe {
            if state.probing || state.retry_at.is_some_and(|until| until > Instant::now()) {
                return None;
            }
            state.probing = true;
        }
        Some(Permit {
            breaker: self,
            generation: state.generation,
            probe,
        })
    }

    pub(super) fn status(&self) -> CircuitStatus {
        let state = self.state.lock().unwrap();
        let now = Instant::now();
        let phase = match state.retry_at {
            None => "closed",
            Some(until) if until > now => "open",
            Some(_) => "half_open",
        };
        CircuitStatus {
            state: phase,
            consecutive_failures: state.failures,
            retry_after_ms: state.retry_at.map_or(0, |until| {
                until.saturating_duration_since(now).as_millis() as u64
            }),
            probing: state.probing,
        }
    }
}

impl Permit<'_> {
    pub(super) fn finish(mut self, failed: bool) {
        let mut state = self.breaker.state.lock().unwrap();
        // Completions from before the circuit opened cannot change the new state.
        if state.generation != self.generation {
            return;
        }
        if failed {
            state.failures = state.failures.saturating_add(1);
            if state.failures >= self.breaker.policy.failures.get() {
                state.retry_at = Some(
                    Instant::now()
                        + Duration::from_secs(self.breaker.policy.cooldown_seconds.get().into()),
                );
                state.generation = state.generation.wrapping_add(1);
            }
        } else {
            state.failures = 0;
            state.retry_at = None;
        }
        if self.probe {
            state.probing = false;
            self.probe = false;
        }
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        if self.probe {
            // A cancelled request or budget reservation error frees the probe slot.
            self.breaker.state.lock().unwrap().probing = false;
        }
    }
}
