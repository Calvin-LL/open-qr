//! How a code is drawn: its colors, its corners and its padding.

use crate::generate::{
    GenerateError,
    canvas::{CornerRadius, color::Color},
    utils::to_precision::ToPrecision,
};
use serde::{Deserialize, Serialize};
use strum_macros::VariantArray;
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// How each part of the code is drawn. The default is the look of the
/// calvin.sh QR tool before any setting is changed: rounded finders and
/// modules on a rounded white background. `Style::square` is the plain code.
///
/// It is read from JSON and from JavaScript as a `StyleOverrides`, so a style
/// there names a base and only the parts and fields it changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "StyleOverrides")]
pub struct Style {
    pub finder_outer: RotatingShapeStyle,
    pub finder_inner: RotatingShapeStyle,
    pub alignment_outer: RotatingShapeStyle,
    pub alignment_inner: RotatingShapeStyle,
    pub alignment_center_outer: ShapeStyle,
    pub alignment_center_inner: ShapeStyle,
    pub modules: ShapeStyle,
    pub modules_neighbor_style: ModuleNeighborStyle,
    pub background: ShapeStyle,
    /// Space between the code and the edge of the background, in modules.
    pub background_padding: f32,
    /// whether to remove the bottom right modules according
    /// to the border radius of the finders
    pub round_bottom_right: bool,
}

impl Default for Style {
    /// The calvin.sh QR tool's defaults: an overall corner radius of 40% and
    /// a background padding of 1.5 modules. Each radius is that share of the
    /// shape's size in modules (7 for a finder, 5 for an alignment pattern,
    /// 1 for a module), as the tool derives them.
    fn default() -> Self {
        let shape = |radius: f32| ShapeStyle::new(Color::BLACK, radius);
        let rotating =
            |radius: f32, rotate: bool| RotatingShapeStyle::new(Color::BLACK, radius, rotate);
        Self {
            finder_outer: rotating(2.8, true),
            finder_inner: rotating(0.8, true),
            alignment_outer: rotating(2.0, false),
            alignment_inner: rotating(0.4, false),
            alignment_center_outer: shape(2.0),
            alignment_center_inner: shape(0.4),
            modules: shape(0.4),
            modules_neighbor_style: ModuleNeighborStyle::Individual,
            background: ShapeStyle::new(Color::WHITE, 4.0),
            background_padding: 1.5,
            round_bottom_right: true,
        }
    }
}

/// A ready-made style to start from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "kebab-case")]
pub enum StyleBase {
    /// `Style::default`, the look of the calvin.sh QR tool.
    #[default]
    Rounded,
    /// `Style::square`, a plain code.
    Square,
}

impl From<StyleBase> for Style {
    fn from(base: StyleBase) -> Self {
        match base {
            StyleBase::Rounded => Self::default(),
            StyleBase::Square => Self::square(),
        }
    }
}

/// A `Style` as JSON and JavaScript give it: a base style and what to change
/// in it. Everything is optional, down to the single fields of a part, so
/// `{"modules": {"color": "#1d4ed8"}}` is the rounded style with blue
/// modules and `{"base": "square", "finderOuter": {"topLeftRadius": 2}}` a
/// plain code with one corner of each finder rounded.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct StyleOverrides {
    /// The style the rest is applied to. Left out, it is `rounded`.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub base: StyleBase,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub finder_outer: Option<RotatingShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub finder_inner: Option<RotatingShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_outer: Option<RotatingShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_inner: Option<RotatingShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_center_outer: Option<ShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_center_inner: Option<ShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub modules: Option<ShapeStyleOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub modules_neighbor_style: Option<ModuleNeighborStyle>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub background: Option<ShapeStyleOverrides>,
    /// Space between the code and the edge of the background, in modules.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub background_padding: Option<f32>,
    /// Whether to remove the bottom right modules according to the border
    /// radius of the finders.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub round_bottom_right: Option<bool>,
}

impl From<StyleOverrides> for Style {
    fn from(input: StyleOverrides) -> Self {
        let base = Style::from(input.base);
        let rotating = |part: &RotatingShapeStyle,
                        overrides: &Option<RotatingShapeStyleOverrides>| {
            overrides
                .as_ref()
                .map_or_else(|| part.clone(), |overrides| part.with(overrides))
        };
        let shape = |part: &ShapeStyle, overrides: &Option<ShapeStyleOverrides>| {
            overrides
                .as_ref()
                .map_or_else(|| part.clone(), |overrides| part.with(overrides))
        };
        Self {
            finder_outer: rotating(&base.finder_outer, &input.finder_outer),
            finder_inner: rotating(&base.finder_inner, &input.finder_inner),
            alignment_outer: rotating(&base.alignment_outer, &input.alignment_outer),
            alignment_inner: rotating(&base.alignment_inner, &input.alignment_inner),
            alignment_center_outer: shape(
                &base.alignment_center_outer,
                &input.alignment_center_outer,
            ),
            alignment_center_inner: shape(
                &base.alignment_center_inner,
                &input.alignment_center_inner,
            ),
            modules: shape(&base.modules, &input.modules),
            modules_neighbor_style: input
                .modules_neighbor_style
                .unwrap_or(base.modules_neighbor_style),
            background: shape(&base.background, &input.background),
            background_padding: input.background_padding.unwrap_or(base.background_padding),
            round_bottom_right: input.round_bottom_right.unwrap_or(base.round_bottom_right),
        }
    }
}

impl Style {
    /// Whether every radius and the padding can be drawn.
    pub(crate) fn validate(&self) -> Result<(), GenerateError> {
        let drawable = |length: f32| length.is_finite() && length >= 0.0;
        let radii = [
            self.finder_outer.corner_radius(0),
            self.finder_inner.corner_radius(0),
            self.alignment_outer.corner_radius(0),
            self.alignment_inner.corner_radius(0),
            self.alignment_center_outer.corner_radius(),
            self.alignment_center_inner.corner_radius(),
            self.modules.corner_radius(),
            self.background.corner_radius(),
        ];
        for radius in radii.iter().flat_map(CornerRadius::to_array) {
            if !drawable(radius) {
                return Err(GenerateError::InvalidOption(format!(
                    "A corner radius must be zero or more modules, not {radius}"
                )));
            }
        }
        if !drawable(self.background_padding) {
            return Err(GenerateError::InvalidOption(format!(
                "The background padding must be zero or more modules, not {}",
                self.background_padding
            )));
        }
        Ok(())
    }

    /// A plain code: black square modules on a square white background with
    /// the 4 module quiet zone the QR standard asks for.
    pub fn square() -> Self {
        let square = ShapeStyle::new(Color::BLACK, 0.0);
        let square_with_rotation = RotatingShapeStyle::new(Color::BLACK, 0.0, false);
        Self {
            finder_outer: square_with_rotation.clone(),
            finder_inner: square_with_rotation.clone(),
            alignment_outer: square_with_rotation.clone(),
            alignment_inner: square_with_rotation,
            alignment_center_outer: square.clone(),
            alignment_center_inner: square.clone(),
            modules: square,
            modules_neighbor_style: ModuleNeighborStyle::Individual,
            background: ShapeStyle::new(Color::WHITE, 0.0),
            background_padding: 4.0,
            round_bottom_right: false,
        }
    }
}

/// How modules that touch are drawn.
#[derive(Debug, Clone, Copy, VariantArray, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum ModuleNeighborStyle {
    /// Every module by itself.
    Individual,
    /// Touching modules as one shape whose inside corners are rounded too.
    CombinedCurved,
    /// Touching modules as one shape, rounded only on its outside corners.
    CombinedFlat,
}

/// How one part of a code is drawn.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ShapeStyle {
    pub(crate) color: Color,
    pub(crate) top_left_radius: f32,
    pub(crate) top_right_radius: f32,
    pub(crate) bottom_right_radius: f32,
    pub(crate) bottom_left_radius: f32,
}

impl ShapeStyle {
    /// `radius` is in modules: one number for every corner, or a
    /// [`CornerRadius`] with one for each.
    pub fn new(color: Color, radius: impl Into<CornerRadius>) -> Self {
        let radius = radius.into();
        Self {
            color,
            top_left_radius: radius.top_left().to_precision(6),
            top_right_radius: radius.top_right().to_precision(6),
            bottom_right_radius: radius.bottom_right().to_precision(6),
            bottom_left_radius: radius.bottom_left().to_precision(6),
        }
    }

    pub(crate) fn corner_radius(&self) -> CornerRadius {
        CornerRadius::new(
            self.top_left_radius,
            self.top_right_radius,
            self.bottom_right_radius,
            self.bottom_left_radius,
        )
    }

    pub(crate) fn is_all_zero(&self) -> bool {
        self.corner_radius().is_all_zero()
    }
}

/// A [`ShapeStyle`] for the finders and the alignment patterns.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct RotatingShapeStyle {
    pub(crate) color: Color,
    pub(crate) top_left_radius: f32,
    pub(crate) top_right_radius: f32,
    pub(crate) bottom_right_radius: f32,
    pub(crate) bottom_left_radius: f32,
    /// Whether the shape turns with the corner of the code it is in.
    pub(crate) rotate: bool,
}

impl RotatingShapeStyle {
    /// `radius` is in modules: one number for every corner, or a
    /// [`CornerRadius`] with one for each.
    ///
    /// With `rotate` the shape turns with the corner of the code it is in, so
    /// that the same corner of every finder points outward.
    pub fn new(color: Color, radius: impl Into<CornerRadius>, rotate: bool) -> Self {
        let radius = radius.into();
        Self {
            color,
            top_left_radius: radius.top_left().to_precision(6),
            top_right_radius: radius.top_right().to_precision(6),
            bottom_right_radius: radius.bottom_right().to_precision(6),
            bottom_left_radius: radius.bottom_left().to_precision(6),
            rotate,
        }
    }

    pub(crate) fn corner_radius(&self, rotation_quarter: i8) -> CornerRadius {
        CornerRadius::new(
            self.top_left_radius,
            self.top_right_radius,
            self.bottom_right_radius,
            self.bottom_left_radius,
        )
        .to_rotated(rotation_quarter)
    }

    pub(crate) fn is_all_zero(&self) -> bool {
        self.corner_radius(0).is_all_zero()
    }
}

/// The fields of a `ShapeStyle` to change. A field left out keeps the
/// value of the style being changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct ShapeStyleOverrides {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub color: Option<Color>,
    /// The radius of every corner without one of its own below, in modules.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_left_radius: Option<f32>,
}

impl ShapeStyle {
    /// This style with the fields `overrides` names replaced.
    pub(crate) fn with(&self, overrides: &ShapeStyleOverrides) -> Self {
        let radius = |corner: Option<f32>, own: f32| corner.or(overrides.radius).unwrap_or(own);
        Self::new(
            overrides.color.unwrap_or(self.color),
            CornerRadius::new(
                radius(overrides.top_left_radius, self.top_left_radius),
                radius(overrides.top_right_radius, self.top_right_radius),
                radius(overrides.bottom_right_radius, self.bottom_right_radius),
                radius(overrides.bottom_left_radius, self.bottom_left_radius),
            ),
        )
    }
}

/// The fields of a `RotatingShapeStyle` to change. A field left out keeps the
/// value of the style being changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct RotatingShapeStyleOverrides {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub color: Option<Color>,
    /// The radius of every corner without one of its own below, in modules.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub rotate: Option<bool>,
}

impl RotatingShapeStyle {
    /// This style with the fields `overrides` names replaced.
    pub(crate) fn with(&self, overrides: &RotatingShapeStyleOverrides) -> Self {
        let radius = |corner: Option<f32>, own: f32| corner.or(overrides.radius).unwrap_or(own);
        Self::new(
            overrides.color.unwrap_or(self.color),
            CornerRadius::new(
                radius(overrides.top_left_radius, self.top_left_radius),
                radius(overrides.top_right_radius, self.top_right_radius),
                radius(overrides.bottom_right_radius, self.bottom_right_radius),
                radius(overrides.bottom_left_radius, self.bottom_left_radius),
            ),
            overrides.rotate.unwrap_or(self.rotate),
        )
    }
}
