//! Compile-fail coverage for the extensible warning-kind contract.

use mapsplice::WarningKind;

fn classify(kind: WarningKind) -> &'static str {
    match kind {
        WarningKind::AnchorlessDependencyClause => "anchorless",
    }
}

fn main() {
    let _ = classify(WarningKind::AnchorlessDependencyClause);
}
