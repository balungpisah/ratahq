//! Opt-in write-path profiling. Ordinary builds use zero-sized timers and identity futures.
//! Enable with `--cfg ratahq_write_path_profile`; events never contain request data.

#[cfg(ratahq_write_path_profile)]
mod enabled;
#[cfg(ratahq_write_path_profile)]
pub use enabled::{Observer, Samples, Timing};

#[cfg(not(ratahq_write_path_profile))]
mod disabled {
    use std::future::Future;

    pub struct Timing;
    #[derive(Clone, Copy)]
    pub struct Observer;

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
        pub fn observe<F: Future>(&mut self, _: &'static str, future: F) -> F {
            future
        }
    }
    impl Observer {
        #[inline(always)]
        pub fn observe<F: Future>(self, _: &'static str, future: F) -> F {
            future
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn ordinary_build_is_zero_sized_and_preserves_the_future_type() {
            assert_eq!(std::mem::size_of::<Timing>(), 0);
            assert_eq!(std::mem::size_of::<Observer>(), 0);
            fn same_type<T>(_: &T, _: &T) {}
            let future = std::future::ready(42);
            let observed = Timing::start("disabled").observe("phase", std::future::ready(42));
            same_type(&future, &observed);
            let observed = Observer.observe("phase", std::future::ready(42));
            same_type(&future, &observed);
        }
    }
}
#[cfg(not(ratahq_write_path_profile))]
pub use disabled::{Observer, Timing};
