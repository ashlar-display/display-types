//! Resolved display configuration type.

mod change;

pub use change::ChangeKind;

use crate::signal::default_pixel_repetition;
use crate::{
    ColorBitDepth, ColorFormat, Eotf, LinkMode, PixelRepetition, SignalColorimetry, SignalRange,
    VideoMode, Vrr, repeated_form,
};

/// A resolved display configuration ready to program into hardware.
///
/// `ResolvedDisplayConfig` holds what a source sends: the video mode, the color encoding and bit
/// depth, the link and its compression, how the pixels are to be read (range, colorimetry,
/// transfer function, pixel repetition), and whether ALLM and a variable refresh rate are on.
/// A negotiation engine produces it, or a caller builds it by hand; a driver and an InfoFrame
/// encoder read it.
///
/// The mode is private so that a pixel-repeated format that [`repeated_form`] recognizes is
/// stored as the link carries it, whichever way the configuration came to be, loading included.
/// Recognizing one takes the mode's timing: a mode given with only part of it may be stored as
/// given.
///
/// [`new`][Self::new] takes what has no safe default. The rest starts as standard colorimetry,
/// SDR, no ALLM, no variable refresh rate and, unless widening the mode needs one stated, no
/// stated pixel repetition, and is set with the `with_*` methods.
///
/// Neither checks one value against another: an encoding, depth, link, range, colorimetry,
/// transfer function, variable refresh rate or pixel repetition that does not fit the rest is
/// kept as given, and whoever builds the configuration answers for how they fit.
///
/// # Design note
///
/// This type lives in `display-types` so that drivers, InfoFrame encoders, and
/// compositors can consume negotiation output without a direct dependency on the
#[cfg_attr(
    feature = "alloc",
    doc = " negotiation engine. This mirrors how [`DisplayCapabilities`][crate::DisplayCapabilities] lives here so"
)]
#[cfg_attr(
    not(feature = "alloc"),
    doc = " negotiation engine. This mirrors how `DisplayCapabilities` lives here so"
)]
/// negotiation engines can consume parser output without depending on the parser.
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Stored"))]
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDisplayConfig {
    /// In its [`repeated_form`].
    mode: VideoMode,

    /// Color encoding format for this configuration.
    pub color_encoding: ColorFormat,

    /// Color bit depth per channel.
    pub bit_depth: ColorBitDepth,

    /// The link the video is sent on, with its rate and compression where it is FRL.
    pub link: LinkMode,

    /// The quantization range of what is sent.
    pub range: SignalRange,

    /// The colorimetry of what is sent.
    pub colorimetry: SignalColorimetry,

    /// The transfer function of what is sent.
    pub transfer: Eotf,

    /// Whether the sink is asked for its low latency mode (ALLM).
    pub allm: bool,

    /// Whether the refresh rate varies, and between which rates.
    pub vrr: Vrr,

    /// The extra copies of each pixel, or `None` where nothing states them:
    /// [`effective_pixel_repetition`][Self::effective_pixel_repetition] gives the number that
    /// applies. It is stated for a mode that was widened by more copies than its VIC has
    /// unstated, so that the number matches the mode.
    pub pixel_repetition: Option<PixelRepetition>,
}

impl ResolvedDisplayConfig {
    /// A configuration of `mode` in `color_encoding` at `bit_depth` on `link`, in `range`.
    ///
    /// The range is an argument because a wrong one shows as crushed or washed-out blacks and
    /// sources differ in what they send; [`format_default_range`][crate::format_default_range]
    /// gives the usual one. `mode` is stored as [`with_mode`][Self::with_mode] stores it.
    #[must_use]
    pub fn new(
        mode: VideoMode,
        color_encoding: ColorFormat,
        bit_depth: ColorBitDepth,
        link: LinkMode,
        range: SignalRange,
    ) -> Self {
        let (mode, pixel_repetition) = as_carried(&mode);
        Self {
            mode,
            color_encoding,
            bit_depth,
            link,
            range,
            colorimetry: SignalColorimetry::Standard,
            transfer: Eotf::TraditionalGammaSdr,
            allm: false,
            vrr: Vrr::No,
            pixel_repetition,
        }
    }

    /// The video mode, in its [`repeated_form`].
    #[must_use]
    pub fn mode(&self) -> &VideoMode {
        &self.mode
    }

    /// The same configuration of `mode`, stored in its [`repeated_form`]: with its pixels
    /// repeated where its timing shows it to be a pixel-repeated format held unrepeated.
    ///
    /// The pixel repetition belongs to the mode, so a stated one is dropped: state it again
    /// with [`with_pixel_repetition`][Self::with_pixel_repetition]. Where the widening added
    /// more copies than the VIC has unstated, as for a mode that names a VIC whose repetition
    /// is a choice, that number is stated.
    #[must_use]
    pub fn with_mode(mut self, mode: VideoMode) -> Self {
        (self.mode, self.pixel_repetition) = as_carried(&mode);
        self
    }

    /// The same configuration in `colorimetry`.
    #[must_use]
    pub fn with_colorimetry(mut self, colorimetry: SignalColorimetry) -> Self {
        self.colorimetry = colorimetry;
        self
    }

    /// The same configuration with the transfer function `transfer`.
    #[must_use]
    pub fn with_transfer(mut self, transfer: Eotf) -> Self {
        self.transfer = transfer;
        self
    }

    /// The same configuration with ALLM asked for or not.
    #[must_use]
    pub fn with_allm(mut self, allm: bool) -> Self {
        self.allm = allm;
        self
    }

    /// The same configuration with the variable refresh rate `vrr`.
    #[must_use]
    pub fn with_vrr(mut self, vrr: Vrr) -> Self {
        self.vrr = vrr;
        self
    }

    /// The same configuration stating `pixel_repetition`.
    #[must_use]
    pub fn with_pixel_repetition(mut self, pixel_repetition: PixelRepetition) -> Self {
        self.pixel_repetition = Some(pixel_repetition);
        self
    }

    /// The extra copies of each pixel that apply: those stated, else the fewest the mode's VIC
    /// allows ([`vic_pixel_repetition`][crate::vic_pixel_repetition]), else none.
    ///
    /// A stated number is given as it is, whether or not the VIC allows it. For a mode stored with
    /// its full timing, its width and pixel clock are those of the link, the copies counted within
    /// them: a rate computed from it is not multiplied by the repetition. A mode given with only
    /// part of its timing may not be recognized ([`repeated_form`]): it is stored as given, and its
    /// width and clock are then not known to be the link's.
    ///
    /// The VIC is found by the mode's timing, as [`repeated_form`] finds it. A mode without its
    /// timing that names no VIC has no repetition unless one is stated.
    #[must_use]
    pub fn effective_pixel_repetition(&self) -> PixelRepetition {
        self.pixel_repetition
            .unwrap_or_else(|| default_pixel_repetition(&self.mode))
    }
}

/// `mode` as the link carries it, and the pixel repetition to state with it: the copies the
/// widening added, where they are not what applies unstated.
fn as_carried(mode: &VideoMode) -> (VideoMode, Option<PixelRepetition>) {
    let form = repeated_form(mode);
    let added = form
        .width
        .checked_div(mode.width)
        .and_then(|factor| factor.checked_sub(1))
        .filter(|&copies| copies > 0)
        .and_then(|copies| u8::try_from(copies).ok())
        .and_then(PixelRepetition::new)
        .filter(|&copies| copies != default_pixel_repetition(&form));
    (form, added)
}

/// A serialized configuration as read, before its mode is put in the form the link carries.
///
/// Compiled for the tests of every build too, so that they cover the conversion.
#[cfg(any(feature = "serde", test))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename = "ResolvedDisplayConfig"))]
// What an error about data that is no configuration names.
#[cfg_attr(feature = "serde", serde(expecting = "struct ResolvedDisplayConfig"))]
struct Stored {
    mode: VideoMode,
    color_encoding: ColorFormat,
    bit_depth: ColorBitDepth,
    link: LinkMode,
    range: SignalRange,
    colorimetry: SignalColorimetry,
    transfer: Eotf,
    allm: bool,
    vrr: Vrr,
    pixel_repetition: Option<PixelRepetition>,
}

#[cfg(any(feature = "serde", test))]
impl From<Stored> for ResolvedDisplayConfig {
    fn from(stored: Stored) -> Self {
        let (mode, added) = as_carried(&stored.mode);
        // Every field is named, so that one added to the configuration cannot be left unread.
        Self {
            mode,
            color_encoding: stored.color_encoding,
            bit_depth: stored.bit_depth,
            link: stored.link,
            range: stored.range,
            colorimetry: stored.colorimetry,
            transfer: stored.transfer,
            allm: stored.allm,
            vrr: stored.vrr,
            pixel_repetition: stored.pixel_repetition.or(added),
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "serde")]
    extern crate std;

    use super::*;
    use crate::cea861::vic_to_mode;
    use crate::{
        DisplayIdInterlaceReading, FrlRate, InterlaceDecoding, InterlaceReading, VrrRange,
    };

    fn config(mode: VideoMode) -> ResolvedDisplayConfig {
        ResolvedDisplayConfig::new(
            mode,
            ColorFormat::Rgb444,
            ColorBitDepth::Depth8,
            LinkMode::Tmds,
            SignalRange::Full,
        )
    }

    /// VIC 6, 1440x480i, as a caller holds it unrepeated: 720 wide at half the clock.
    fn unrepeated_480i() -> VideoMode {
        let mut mode = vic_to_mode(6).unwrap();
        mode.width = 720;
        mode.h_front_porch = 19;
        mode.h_sync_width = 62;
        mode.h_blank = Some(138);
        mode.pixel_clock_khz = Some(13_500);
        mode.source = None;
        mode
    }

    #[test]
    fn new_keeps_its_arguments_and_sets_the_rest_to_nothing() {
        let mode = VideoMode::new(3840, 2160, 60u32, false);
        let link = LinkMode::Frl {
            rate: FrlRate::Rate10Gbps4Lanes,
            dsc: None,
        };
        let cfg = ResolvedDisplayConfig::new(
            mode.clone(),
            ColorFormat::YCbCr444,
            ColorBitDepth::Depth10,
            link,
            SignalRange::Limited,
        );
        assert_eq!(*cfg.mode(), mode);
        assert_eq!(cfg.color_encoding, ColorFormat::YCbCr444);
        assert_eq!(cfg.bit_depth, ColorBitDepth::Depth10);
        assert_eq!(cfg.link, link);
        assert_eq!(cfg.range, SignalRange::Limited);
        assert_eq!(cfg.colorimetry, SignalColorimetry::Standard);
        assert_eq!(cfg.transfer, Eotf::TraditionalGammaSdr);
        assert!(!cfg.allm);
        assert_eq!(cfg.vrr, Vrr::No);
        assert_eq!(cfg.pixel_repetition, None);
    }

    #[test]
    fn each_with_method_sets_its_own_field() {
        let base = config(vic_to_mode(16).unwrap());
        let vrr = Vrr::Enabled(VrrRange::new(48, 120));
        let one = PixelRepetition::new(1).unwrap();

        let mut expected = base.clone();
        expected.colorimetry = SignalColorimetry::Bt2020;
        assert_eq!(
            base.clone().with_colorimetry(SignalColorimetry::Bt2020),
            expected
        );
        let mut expected = base.clone();
        expected.transfer = Eotf::Pq;
        assert_eq!(base.clone().with_transfer(Eotf::Pq), expected);
        let mut expected = base.clone();
        expected.allm = true;
        assert_eq!(base.clone().with_allm(true), expected);
        assert_eq!(base.clone().with_allm(true).with_allm(false), base);
        let mut expected = base.clone();
        expected.vrr = vrr;
        assert_eq!(base.clone().with_vrr(vrr), expected);
        let mut expected = base.clone();
        expected.pixel_repetition = Some(one);
        assert_eq!(base.clone().with_pixel_repetition(one), expected);
    }

    #[test]
    fn new_stores_a_pixel_repeated_mode_with_its_pixels_repeated() {
        let cfg = config(unrepeated_480i());
        assert_eq!(cfg.mode().width, 1440);
        assert_eq!(cfg.mode().h_blank, Some(276));
        assert_eq!(cfg.mode().pixel_clock_khz, Some(27_000));
    }

    #[test]
    fn the_effective_repetition_is_the_vics_where_none_is_stated() {
        let effective = |mode| config(mode).effective_pixel_repetition().get();
        // VIC 6 is always sent twice; VIC 10 may be, and need not; VIC 16 never is.
        assert_eq!(effective(vic_to_mode(6).unwrap()), 1);
        assert_eq!(effective(vic_to_mode(10).unwrap()), 0);
        assert_eq!(effective(vic_to_mode(16).unwrap()), 0);
        // No VIC.
        assert_eq!(effective(VideoMode::new(1234, 567, 60u32, false)), 0);
    }

    #[test]
    fn with_mode_stores_the_mode_as_new_does() {
        let cfg = config(vic_to_mode(16).unwrap()).with_mode(unrepeated_480i());
        assert_eq!(cfg, config(unrepeated_480i()));
    }

    /// A mode 720 wide that names `vic`, a format 1440 or 2880 wide whose repetition is a
    /// choice.
    fn unrepeated_naming(vic: u8) -> VideoMode {
        let mut mode = vic_to_mode(vic).unwrap();
        let factor = mode.width / 720;
        mode.width = 720;
        mode.h_front_porch /= factor;
        mode.h_sync_width /= factor;
        mode.h_blank = mode.h_blank.map(|blank| blank / factor);
        mode.pixel_clock_khz = mode.pixel_clock_khz.map(|khz| khz / u32::from(factor));
        mode
    }

    #[test]
    fn widening_by_more_than_the_vics_own_repetition_states_it() {
        // 2880x480i, sent once to ten times, and 1440x480p, once or twice.
        for (vic, width, copies) in [(10, 2880, 3), (14, 1440, 1)] {
            let cfg = config(unrepeated_naming(vic));
            assert_eq!(cfg.mode().width, width, "VIC {vic}");
            assert_eq!(cfg.pixel_repetition.map(PixelRepetition::get), Some(copies));
            assert_eq!(cfg.effective_pixel_repetition().get(), copies);
        }
        // The same format held at its own width states nothing.
        assert_eq!(config(vic_to_mode(10).unwrap()).pixel_repetition, None);
    }

    #[test]
    fn widening_by_the_vics_own_repetition_states_nothing() {
        assert_eq!(config(unrepeated_480i()).pixel_repetition, None);
    }

    #[test]
    fn with_mode_replaces_a_stated_repetition() {
        let three = PixelRepetition::new(3).unwrap();
        let stated = config(vic_to_mode(10).unwrap()).with_pixel_repetition(three);
        let mode = vic_to_mode(16).unwrap();
        assert_eq!(stated.clone().with_mode(mode).pixel_repetition, None);
        assert_eq!(
            stated.with_mode(unrepeated_naming(14)).pixel_repetition,
            PixelRepetition::new(1)
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_stored_widened_mode_loads_with_the_repetition_it_needs() {
        let mut json = serde_json::to_value(config(vic_to_mode(16).unwrap())).unwrap();
        json["mode"] = serde_json::to_value(unrepeated_naming(10)).unwrap();
        let loaded: ResolvedDisplayConfig = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(loaded, config(unrepeated_naming(10)));
        // A stored number stays.
        json["pixel_repetition"] = serde_json::json!(1);
        let loaded: ResolvedDisplayConfig = serde_json::from_value(json).unwrap();
        assert_eq!(loaded.pixel_repetition, PixelRepetition::new(1));
    }

    #[test]
    fn an_assumed_interlace_reading_does_not_lose_the_repetition() {
        // As a parser gives a DisplayID interlaced timing when nothing settles how to read it.
        let mut mode = vic_to_mode(6).unwrap();
        mode.source = None;
        mode.interlace_reading = Some(InterlaceReading::Assumed(InterlaceDecoding::DisplayId(
            DisplayIdInterlaceReading::FrameActive,
        )));
        assert_eq!(config(mode).effective_pixel_repetition().get(), 1);
    }

    #[test]
    fn a_stated_repetition_is_the_effective_one() {
        let three = PixelRepetition::new(3).unwrap();
        for vic in [6, 16] {
            let cfg = config(vic_to_mode(vic).unwrap()).with_pixel_repetition(three);
            assert_eq!(cfg.effective_pixel_repetition(), three, "VIC {vic}");
        }
    }

    #[test]
    fn a_configuration_as_read_is_the_one_the_constructor_makes() {
        let link = LinkMode::Frl {
            rate: FrlRate::Rate6Gbps4Lanes,
            dsc: None,
        };
        let vrr = Vrr::Permitted(VrrRange::new(48, 60));
        let one = PixelRepetition::new(1).unwrap();
        let stored = Stored {
            mode: unrepeated_480i(),
            color_encoding: ColorFormat::YCbCr422,
            bit_depth: ColorBitDepth::Depth12,
            link,
            range: SignalRange::Limited,
            colorimetry: SignalColorimetry::Bt601,
            transfer: Eotf::Hlg,
            allm: true,
            vrr,
            pixel_repetition: Some(one),
        };
        let built = ResolvedDisplayConfig::new(
            unrepeated_480i(),
            ColorFormat::YCbCr422,
            ColorBitDepth::Depth12,
            link,
            SignalRange::Limited,
        )
        .with_colorimetry(SignalColorimetry::Bt601)
        .with_transfer(Eotf::Hlg)
        .with_allm(true)
        .with_vrr(vrr)
        .with_pixel_repetition(one);
        assert_eq!(ResolvedDisplayConfig::from(stored), built);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn the_stored_form_of_every_field_is_pinned() {
        let cfg = ResolvedDisplayConfig::new(
            vic_to_mode(16).unwrap(),
            ColorFormat::YCbCr422,
            ColorBitDepth::Depth12,
            LinkMode::Frl {
                rate: FrlRate::Rate6Gbps4Lanes,
                dsc: Some(crate::DscConfig::new()),
            },
            SignalRange::Limited,
        )
        .with_colorimetry(SignalColorimetry::Bt2020)
        .with_transfer(Eotf::Pq)
        .with_allm(true)
        .with_vrr(Vrr::Enabled(VrrRange::new(48, 120)))
        .with_pixel_repetition(PixelRepetition::new(2).unwrap());

        // The mode's form is `VideoMode`'s. The others are pinned in their order, which a
        // positional format reads them by.
        let mode = serde_json::to_string(cfg.mode()).unwrap();
        let fields = [
            ("color_encoding", r#""YCbCr422""#),
            ("bit_depth", r#""Depth12""#),
            ("link", r#"{"Frl":{"rate":"Rate6Gbps4Lanes","dsc":{}}}"#),
            ("range", r#""Limited""#),
            ("colorimetry", r#""Bt2020""#),
            ("transfer", r#""Pq""#),
            ("allm", "true"),
            ("vrr", r#"{"Enabled":{"min_hz":48,"max_hz":120}}"#),
            ("pixel_repetition", "2"),
        ];
        let mut named = std::format!(r#"{{"mode":{mode}"#);
        let mut positional = std::format!("[{mode}");
        for (name, value) in fields {
            named += &std::format!(r#","{name}":{value}"#);
            positional += &std::format!(",{value}");
        }
        named.push('}');
        positional.push(']');

        assert_eq!(serde_json::to_string(&cfg).unwrap(), named);
        for stored in [named, positional] {
            let loaded: ResolvedDisplayConfig = serde_json::from_str(&stored).unwrap();
            assert_eq!(loaded, cfg);
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_load_error_names_the_configuration() {
        let error = serde_json::from_str::<ResolvedDisplayConfig>("3").unwrap_err();
        let error = std::string::ToString::to_string(&error);
        assert!(error.contains("struct ResolvedDisplayConfig"), "{error}");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn a_stored_unrepeated_mode_loads_with_its_pixels_repeated() {
        let mut json = serde_json::to_value(config(vic_to_mode(16).unwrap())).unwrap();
        json["mode"] = serde_json::to_value(unrepeated_480i()).unwrap();
        let loaded: ResolvedDisplayConfig = serde_json::from_value(json).unwrap();
        assert_eq!(loaded, config(unrepeated_480i()));
    }
}
