use serde::{Deserialize, Serialize};
use strum_macros::EnumIter;
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum SourceExternal {
    Finder,
    Timing,
    Alignment,
    Version,
    Format,
    Terminator,
    Padding,
    ErrorCorrection,
    DarkModule,
    Image,
    Segment { index: u16 },
}

impl SourceExternal {
    pub fn to_string(&self) -> String {
        match self {
            SourceExternal::Finder => "finder".to_string(),
            SourceExternal::Timing => "timing".to_string(),
            SourceExternal::Alignment => "alignment".to_string(),
            SourceExternal::Version => "version".to_string(),
            SourceExternal::Format => "format".to_string(),
            SourceExternal::Terminator => "terminator".to_string(),
            SourceExternal::Padding => "padding".to_string(),
            SourceExternal::ErrorCorrection => "error_correction".to_string(),
            SourceExternal::DarkModule => "dark_module".to_string(),
            SourceExternal::Image => "image".to_string(),
            SourceExternal::Segment { index } => format!("segment_{}", index),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter)]
pub enum SourceInternal {
    FinderInner,
    FinderOuter,
    /// the inside white space of the finder
    FinderPadding,
    /// the outside white space of the finder
    FinderMargin,

    Timing,

    AlignmentInner,
    AlignmentOuter,
    /// the inside white space of the alignment
    AlignmentPadding,

    AlignmentCenterInner,
    AlignmentCenterOuter,
    /// the inside white space of the alignment
    AlignmentCenterPadding,

    Version,
    Format,
    Terminator,
    Padding,
    ErrorCorrection,
    DarkModule,
    Image,
    Segment {
        index: u16,
    },
}

impl SourceInternal {
    pub fn to_external(&self) -> SourceExternal {
        match self {
            SourceInternal::FinderInner => SourceExternal::Finder,
            SourceInternal::FinderOuter => SourceExternal::Finder,
            SourceInternal::FinderPadding => SourceExternal::Finder,
            SourceInternal::FinderMargin => SourceExternal::Finder,
            SourceInternal::Timing => SourceExternal::Timing,
            SourceInternal::AlignmentInner => SourceExternal::Alignment,
            SourceInternal::AlignmentOuter => SourceExternal::Alignment,
            SourceInternal::AlignmentPadding => SourceExternal::Alignment,
            SourceInternal::AlignmentCenterInner => SourceExternal::Alignment,
            SourceInternal::AlignmentCenterOuter => SourceExternal::Alignment,
            SourceInternal::AlignmentCenterPadding => SourceExternal::Alignment,
            SourceInternal::Version => SourceExternal::Version,
            SourceInternal::Format => SourceExternal::Format,
            SourceInternal::Terminator => SourceExternal::Terminator,
            SourceInternal::Padding => SourceExternal::Padding,
            SourceInternal::ErrorCorrection => SourceExternal::ErrorCorrection,
            SourceInternal::DarkModule => SourceExternal::DarkModule,
            SourceInternal::Image => SourceExternal::Image,
            SourceInternal::Segment { index } => SourceExternal::Segment { index: *index },
        }
    }

    pub fn is_module(&self) -> bool {
        match self {
            SourceInternal::FinderInner => false,
            SourceInternal::FinderOuter => false,
            SourceInternal::FinderPadding => false,
            SourceInternal::FinderMargin => false,
            SourceInternal::AlignmentInner => false,
            SourceInternal::AlignmentOuter => false,
            SourceInternal::AlignmentPadding => false,
            SourceInternal::AlignmentCenterInner => false,
            SourceInternal::AlignmentCenterOuter => false,
            SourceInternal::AlignmentCenterPadding => false,
            _ => true,
        }
    }
}
