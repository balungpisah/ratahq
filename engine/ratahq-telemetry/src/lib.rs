//! Shared process telemetry: structured log lines, the exported metric vocabulary, and opt-in
//! write-path profiling. Ordinary builds use zero-sized timers and identity futures; enable the
//! profiler with `--cfg ratahq_write_path_profile`. Events never contain request data.

pub mod log;
pub mod metrics;

use std::time::Duration;

#[cfg(ratahq_write_path_profile)]
mod enabled;
#[cfg(ratahq_write_path_profile)]
pub use enabled::{Observer, Timing};

/// Collected phase durations for the profiling harness.
#[derive(Default)]
pub struct Samples(Vec<Duration>);

impl Samples {
    pub fn push(&mut self, value: Duration) {
        self.0.push(value);
    }
    pub fn median_us(&self) -> f64 {
        let mut values = self.0.clone();
        values.sort();
        values
            .get(values.len() / 2)
            .map_or(0.0, |value| value.as_secs_f64() * 1e6)
    }
}

#[cfg(not(ratahq_write_path_profile))]
mod disabled {
    use std::future::Future;

    pub struct Timing;
    #[derive(Clone, Copy)]
    pub struct Observer;

    // The signatures match the profiling build's: `Timing::observe` holds the timer borrow for
    // the life of the future, so code that compiles here also compiles with the profiler on.
    impl Timing {
        #[inline(always)]
        pub fn start(_: &'static str) -> Self {
            Self
        }
        #[inline(always)]
        pub fn api(_: &'static str) -> Self {
            Self
        }
        #[inline(always)]
        pub fn mark(&mut self, _: &'static str) {}
        #[inline(always)]
        pub fn observer(&self) -> Observer {
            Observer
        }
        #[inline(always)]
        pub fn observe<F: Future>(
            &mut self,
            _: &'static str,
            future: F,
        ) -> impl Future<Output = F::Output> {
            future
        }
    }
    impl Observer {
        #[inline(always)]
        pub fn observe<F: Future>(
            self,
            _: &'static str,
            future: F,
        ) -> impl Future<Output = F::Output> {
            future
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn ordinary_build_is_zero_sized_and_adds_nothing_to_the_future() {
            assert_eq!(std::mem::size_of::<Timing>(), 0);
            assert_eq!(std::mem::size_of::<Observer>(), 0);
            let inner = std::future::ready([0_u8; 24]);
            let mut timing = Timing::start("disabled");
            let observed = timing.observe("phase", std::future::ready([0_u8; 24]));
            assert_eq!(
                std::mem::size_of_val(&observed),
                std::mem::size_of_val(&inner)
            );
            let observed = Observer.observe("phase", std::future::ready([0_u8; 24]));
            assert_eq!(
                std::mem::size_of_val(&observed),
                std::mem::size_of_val(&inner)
            );
        }
    }
}
#[cfg(not(ratahq_write_path_profile))]
pub use disabled::{Observer, Timing};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_is_the_upper_middle_sample() {
        let mut samples = Samples::default();
        assert_eq!(samples.median_us(), 0.0);
        for micros in [30, 10, 20, 40] {
            samples.push(Duration::from_micros(micros));
        }
        assert_eq!(samples.median_us(), 30.0);
    }
}
