//! Compile-fail coverage for the extensible run-outcome contract.

use mapsplice::RunOutcome;

fn main() {
    let _outcome = RunOutcome {
        stdout: None,
        written_path: None,
        warnings: Vec::new(),
    };
}
