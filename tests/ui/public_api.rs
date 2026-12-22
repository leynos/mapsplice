//! Integration smoke test for the public `mapsplice` API surface.

use camino::Utf8PathBuf;
use mapsplice::{
    CommandKind,
    ExportError,
    ExportFormat,
    GlobalOptions,
    MapspliceError,
    PhaseNumber,
    RoadmapAnchor,
    RoadmapError,
    RoadmapResult,
    parse_anchor,
    parse_fragment_text,
    parse_roadmap_text,
};

/// The format name must be usable where a `const` string is required.
const JSON_FORMAT: &str = ExportFormat::Json.as_str();

/// `ExportError::class` must stay callable from a `const fn` body.
const fn export_class(error: &ExportError) -> &'static str { ExportError::class(error) }

/// `MapspliceError::class` must stay callable from a `const fn` body.
const fn mapsplice_class(error: &MapspliceError) -> &'static str { MapspliceError::class(error) }

/// `RoadmapError::class` must stay callable from a `const fn` body.
const fn roadmap_class(error: &RoadmapError) -> &'static str { RoadmapError::class(error) }

/// The domain result alias must remain usable in a public signature.
fn parse_public_anchor(value: &str) -> RoadmapResult<RoadmapAnchor> { parse_anchor(value) }

/// `PhaseNumber::new` must remain usable in a constant context, including zero.
const ZERO_PHASE: PhaseNumber = {
    let result = PhaseNumber::new(0);
    let phase = match &result {
        Ok(phase) => *phase,
        Err(_) => panic!("phase zero must be constructible"),
    };
    // Avoid a const destructor for the result on toolchains without
    // `const_destruct`; the value is observed above.
    core::mem::forget(result);
    phase
};

/// `PhaseNumber::get` must remain callable in a constant context.
const ZERO_PHASE_VALUE: u32 = ZERO_PHASE.get();

fn main() {
    assert_eq!(ZERO_PHASE_VALUE, 0, "phase zero must stay zero");
    assert_eq!(JSON_FORMAT, "json");

    let drift = ExportError::Drift {
        export: Utf8PathBuf::from("roadmap.json"),
        roadmap: Utf8PathBuf::from("roadmap.md"),
        differences: String::new(),
        regenerate: String::new(),
    };
    assert_eq!(export_class(&drift), "export_drift");

    let invalid = ExportError::InvalidCommitted {
        path: Utf8PathBuf::from("roadmap.json"),
        message: String::new(),
    };
    assert_eq!(export_class(&invalid), "invalid_export");

    let serialization = ExportError::Serialization {
        message: String::new(),
    };
    assert_eq!(export_class(&serialization), "json_serialization");
    assert_eq!(
        mapsplice_class(&MapspliceError::Export(serialization)),
        "json_serialization"
    );

    let roadmap_error = RoadmapError::UnexpectedFragment { command: "delete" };
    assert_eq!(
        roadmap_class(&roadmap_error),
        "unexpected_fragment",
        "direct domain classification must be stable"
    );
    let boundary: MapspliceError = roadmap_error.into();
    assert_eq!(
        mapsplice_class(&boundary),
        "unexpected_fragment",
        "classification after conversion must match the domain class"
    );

    let anchor: RoadmapAnchor =
        parse_public_anchor("1.2.3").expect("anchor should parse through the domain alias");
    let _command = CommandKind::Delete { anchor };
    let _complete = CommandKind::Complete {
        anchor,
        suffix: Some("— done".to_owned()),
        detail: Some(1),
    };
    let _export = CommandKind::Export {
        format: ExportFormat::Json,
        check: None,
    };
    let _global = GlobalOptions { in_place: true };
    let _roadmap = parse_roadmap_text(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
    )
    .expect("roadmap should parse");
    let _fragment = parse_fragment_text("- [ ] 1.1.1. Task.\n")
        .expect("fragment should parse");
}