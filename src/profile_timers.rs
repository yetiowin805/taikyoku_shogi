//! Optional wall-time buckets for search-speed profiling (`--features search-profile`).

use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static TOTALS: RefCell<Report> = RefCell::default();
}

pub fn reset() {
    TOTALS.set(Report::default());
}

pub fn report() -> Report {
    TOTALS.with_borrow(|totals| *totals)
}

#[must_use = "keep the timer alive until the profiled work ends"]
pub struct Scope {
    start: Instant,
    counter: fn(&mut Report) -> &mut u128,
}

impl Drop for Scope {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed().as_nanos();
        TOTALS.with_borrow_mut(|totals| {
            let ns = (self.counter)(totals);
            *ns = ns.saturating_add(elapsed);
        });
    }
}

// Each bucket has one guard and one matching field in the per-thread report.
macro_rules! timers {
    ($($guard:ident => $field:ident),+ $(,)?) => {
        #[derive(Debug, Default, Clone, Copy)]
        pub struct Report {
            $(pub $field: u128,)+
        }

        $(pub fn $guard() -> Scope {
            Scope { start: Instant::now(), counter: |report| &mut report.$field }
        })+
    };
}

timers! {
    eval_scope => eval_ns,
    gen_scope => gen_ns,
    two_step_scope => two_step_ns,
    standard_gen_scope => standard_gen_ns,
    fe_gen_scope => fe_gen_ns,
    atk_scope => atk_ns,
    make_scope => make_ns,
    order_scope => order_ns,
}
