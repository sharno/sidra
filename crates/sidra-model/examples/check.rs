//! Runs the model checker with progress reports:
//!     cargo run --release -p sidra-model --example check [faults|hedge]  # exhaustive, small scenario
//!     cargo run --release -p sidra-model --example check fence|last-ts|keep-fences
//!         # that protocol rule broken: search must find a violation
use sidra_model::{Config, Rule, model, small, without};
use stateright::report::WriteReporter;
use stateright::{Checker, HasDiscoveries, Model};

fn main() {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut out = std::io::stdout();
    let mut reporter = WriteReporter::new(&mut out);
    let mut broken = |rule| {
        let checker = model(without(rule))
            .checker()
            .threads(threads)
            .finish_when(HasDiscoveries::AnyFailures)
            .spawn_bfs()
            .report(&mut reporter);
        let found = [
            "acknowledged writes stay visible",
            "durable writes stay visible",
            "log order is timestamp order",
        ]
        .iter()
        .any(|p| checker.discovery(p).is_some());
        assert!(found, "no violation without {rule:?}");
    };
    match std::env::args().nth(1).as_deref() {
        Some("fence") => broken(Rule::Fence),
        Some("last-ts") => broken(Rule::LastTs),
        Some("keep-fences") => broken(Rule::KeepFences),
        mode => {
            // One fault, or one hedged log put, on top of `small`.
            let (max_faults, max_hedges) = match mode {
                Some("faults") => (1, 0),
                Some("hedge") => (0, 1),
                _ => (0, 0),
            };
            model(Config {
                max_faults,
                max_hedges,
                ..small()
            })
            .checker()
            .threads(threads)
            // Depth-first keeps only the visited set, not a frontier of
            // whole states: the fault search outgrows memory breadth-first.
            .spawn_dfs()
            .report(&mut reporter)
            .assert_properties();
        }
    }
}
