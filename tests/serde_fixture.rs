//! The `serde` wire form of mode sources, pinned: every `ModeSource` variant and the names
//! of the enums a dump holds, compared verbatim with `testdata/serde/mode_source.json`.
//!
//! A rename of a variant, field or enum value fails here. Such a change breaks dumps written
//! before it: change the fixture by hand and record it under "Breaking changes" in the
//! changelog. There is deliberately no mode that rewrites the fixture.
#![cfg(feature = "serde")]

use display_types::{
    CvtRate, DescriptorPlace, DisplayIdContainer, DisplayIdTiming, DmtId, DtdArea,
    EstablishedIiiTiming, EstablishedTiming, HdmiVic, ModeSource, TimingCode, Vic,
};
use serde::{Deserialize, Serialize};

const FIXTURE: &str = include_str!("../testdata/serde/mode_source.json");

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Fixture {
    mode_sources: Vec<ModeSource>,
    established_timings: Vec<EstablishedTiming>,
    established_iii_timings: Vec<EstablishedIiiTiming>,
    cvt_rates: Vec<CvtRate>,
    display_id_timings: Vec<DisplayIdTiming>,
}

/// One source per variant, and each alternative of the parts they hold.
fn mode_sources() -> Vec<ModeSource> {
    vec![
        ModeSource::Established {
            timing: EstablishedTiming::M640x480At60,
        },
        ModeSource::EstablishedIii {
            slot: 3,
            timing: EstablishedIiiTiming::M1280x768At60Rb,
        },
        ModeSource::Standard {
            place: None,
            index: 7,
            dmt_id: Some(DmtId::new(0x23)),
        },
        ModeSource::Standard {
            place: Some(DescriptorPlace::Descriptor { slot: 1 }),
            index: 5,
            dmt_id: None,
        },
        ModeSource::Standard {
            place: Some(DescriptorPlace::VtbExt { block: 2 }),
            index: 60,
            dmt_id: None,
        },
        ModeSource::Cvt3Byte {
            place: DescriptorPlace::Descriptor { slot: 2 },
            index: 3,
            rate: CvtRate::At60Rb,
        },
        ModeSource::Cvt3Byte {
            place: DescriptorPlace::VtbExt { block: 2 },
            index: 39,
            rate: CvtRate::At50,
        },
        ModeSource::Dtd {
            block: 0,
            area: DtdArea::Descriptors,
            index: 0,
        },
        ModeSource::Dtd {
            block: 2,
            area: DtdArea::VtbExt,
            index: 5,
        },
        ModeSource::Svd {
            block: 1,
            index: 3,
            vic: Vic::new(16),
        },
        ModeSource::Y420Vdb {
            block: 1,
            index: 0,
            vic: Vic::new(97),
        },
        ModeSource::DisplayId {
            block: 1,
            container: DisplayIdContainer::Section,
            timing: DisplayIdTiming::TypeI,
            index: 0,
            code: None,
        },
        ModeSource::DisplayId {
            block: 1,
            container: DisplayIdContainer::Section,
            timing: DisplayIdTiming::TypeVIII,
            index: 1,
            code: Some(TimingCode::Vic(Vic::new(300))),
        },
        ModeSource::DisplayId {
            block: 1,
            container: DisplayIdContainer::Section,
            timing: DisplayIdTiming::TypeIV,
            index: 0,
            code: Some(TimingCode::HdmiVic(HdmiVic::new(1))),
        },
        ModeSource::DisplayId {
            block: 2,
            container: DisplayIdContainer::CtaDataBlock,
            timing: DisplayIdTiming::TypeVII,
            index: 0,
            code: None,
        },
        ModeSource::DisplayId {
            block: 1,
            container: DisplayIdContainer::Section,
            timing: DisplayIdTiming::VesaTimings,
            index: 4,
            code: Some(TimingCode::Dmt(DmtId::new(0x52))),
        },
        ModeSource::Table(TimingCode::Vic(Vic::new(16))),
        ModeSource::Table(TimingCode::Dmt(DmtId::new(0x52))),
        ModeSource::Table(TimingCode::HdmiVic(HdmiVic::new(4))),
        ModeSource::Extension {
            block: 3,
            tag: 0x70,
            index: 2,
        },
    ]
}

fn fixture() -> Fixture {
    use DisplayIdTiming::*;
    Fixture {
        mode_sources: mode_sources(),
        established_timings: EstablishedTiming::ALL.to_vec(),
        established_iii_timings: EstablishedIiiTiming::ALL.to_vec(),
        cvt_rates: CvtRate::ALL.to_vec(),
        display_id_timings: vec![
            TypeI,
            TypeII,
            TypeIII,
            TypeIV,
            TypeV,
            TypeVI,
            TypeVII,
            TypeVIII,
            TypeIX,
            TypeX,
            VesaTimings,
            CtaTimings,
        ],
    }
}

#[test]
fn serializes_to_the_fixture() {
    let json = serde_json::to_string_pretty(&fixture()).unwrap();
    assert_eq!(json.trim_end(), FIXTURE.trim_end());
}

#[test]
fn deserializes_from_the_fixture() {
    let parsed: Fixture = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(parsed, fixture());
}

#[test]
fn each_mode_source_round_trips() {
    for source in mode_sources() {
        let json = serde_json::to_string(&source).unwrap();
        let back: ModeSource = serde_json::from_str(&json).unwrap();
        assert_eq!(back, source, "{json}");
    }
}

/// Dumps written by 0.7 do not load: the variants are gone, and `Dtd` needs `area`.
#[test]
fn old_forms_are_rejected() {
    for old in [
        r#"{"Vic":16}"#,
        r#"{"DmtId":82}"#,
        r#"{"Dtd":{"block":0,"index":0}}"#,
    ] {
        assert!(serde_json::from_str::<ModeSource>(old).is_err(), "{old}");
    }
}
