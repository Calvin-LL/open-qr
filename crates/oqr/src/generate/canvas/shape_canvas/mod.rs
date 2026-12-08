mod shapes;
use crate::generate::{
    canvas::svg::{Element, Group, Image, RawSvg, Svg, write_svg_num},
    image_data::ImageData,
    source::{SourceExternal, SourceInternal},
    utils::XY,
};
use quick_xml::Writer;
use quick_xml::events::{BytesStart, Event};
pub use shapes::*;
use std::{hash::Hash, io::Cursor};
use strum::VariantArray;
use strum_macros::{EnumIter, VariantArray};

pub mod color;
pub mod svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter, VariantArray)]
pub enum ShapeType {
    FinderInner,
    FinderOuter,
    AlignmentOuter,
    AlignmentInner,
    AlignmentCenterOuter,
    AlignmentCenterInner,
    Module,
}

pub struct ShapeCanvas<'a> {
    next_id: u16,
    /// the first param is id (unique across all shapes)
    polygons: Vec<(u16, Polygon, ShapeType)>,
    /// the first param is id (unique across all shapes)
    rectangles: Vec<(u16, Rectangle, ShapeType)>,
    background: Option<Rectangle>,
    image: Option<(&'a ImageData, XY<f32>, XY<f32>)>,
    overlay_rectangles: Vec<(Rectangle, SourceInternal)>,
}

impl<'a> ShapeCanvas<'a> {
    pub fn new() -> Self {
        Self {
            next_id: 0,
            polygons: Vec::new(),
            rectangles: Vec::new(),
            background: None,
            image: None,
            overlay_rectangles: Vec::new(),
        }
    }

    fn next_id(&mut self) -> u16 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_polygon(&mut self, polygon: Polygon, shape_type: ShapeType) -> u16 {
        let id = self.next_id();
        self.polygons.push((id, polygon, shape_type));
        id
    }

    pub fn add_rectangle(&mut self, rectangle: Rectangle, shape_type: ShapeType) -> u16 {
        let id = self.next_id();
        self.rectangles.push((id, rectangle, shape_type));
        id
    }

    pub fn reserve_rectangles(&mut self, additional: usize) {
        self.rectangles.reserve(additional);
    }

    pub fn add_background(&mut self, rectangle: Rectangle) {
        self.background = Some(rectangle);
    }

    pub fn add_overlay_rectangle(&mut self, rectangle: Rectangle, source: SourceInternal) {
        self.overlay_rectangles.push((rectangle, source));
    }

    pub fn add_image(&mut self, image: &'a ImageData, position: XY<f32>, size: XY<f32>) {
        self.image = Some((image, position, size));
    }

    pub fn remove_rectangles_blocked_by_image(&mut self, margin_modules: f32, alpha_threshold: u8) {
        let Some((image, XY(image_x, image_y), XY(image_width, _image_height))) = &self.image
        else {
            return;
        };

        // the multiplier is the ratio of the image width to the resized width
        // so we can multiply the qr code pixel coordinates by the multiplier to get the image pixel coordinates
        let multiplier = image.width() as f32 / image_width;

        // this is faster than looping through the image
        // because only a few alignment rectangles are likely to be blocked by the image
        let ids_to_remove: Vec<u16> = self
            .rectangles
            .iter()
            .filter_map(|(id, rectangle, _)| {
                let rect_center_x = rectangle.position().x() + rectangle.width() / 2.0;
                let rect_center_y = rectangle.position().y() + rectangle.height() / 2.0;
                let rect_max_size = rectangle.width().max(rectangle.height());

                if image.is_opaque_around(
                    (rect_center_x - image_x) * multiplier,
                    (rect_center_y - image_y) * multiplier,
                    (rect_max_size * 0.51 + margin_modules) * multiplier,
                    alpha_threshold,
                ) {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();

        self.rectangles
            .retain(|(i, _, _)| !ids_to_remove.contains(i));
    }

    pub fn remove_rectangles_type(&mut self, shape_type: ShapeType) {
        self.rectangles.retain(|(_, _, t)| *t != shape_type);
    }

    pub fn remove_rectangles_types(&mut self, shape_types: &[ShapeType]) {
        self.rectangles.retain(|(_, _, t)| !shape_types.contains(t));
    }

    pub fn bounds(&self) -> ((f32, f32), (f32, f32)) {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (_, polygon, _) in &self.polygons {
            let ((p_min_x, p_min_y), (p_max_x, p_max_y)) = polygon.bounds();
            min_x = min_x.min(p_min_x);
            min_y = min_y.min(p_min_y);
            max_x = max_x.max(p_max_x);
            max_y = max_y.max(p_max_y);
        }
        for (_, rectangle, _) in &self.rectangles {
            let ((r_min_x, r_min_y), (r_max_x, r_max_y)) = rectangle.bounds();
            min_x = min_x.min(r_min_x);
            min_y = min_y.min(r_min_y);
            max_x = max_x.max(r_max_x);
            max_y = max_y.max(r_max_y);
        }
        if let Some(background) = &self.background {
            let ((b_min_x, b_min_y), (b_max_x, b_max_y)) = background.bounds();
            min_x = min_x.min(b_min_x);
            min_y = min_y.min(b_min_y);
            max_x = max_x.max(b_max_x);
            max_y = max_y.max(b_max_y);
        }
        ((min_x, min_y), (max_x, max_y))
    }

    pub fn max_dimension_size(&self) -> f32 {
        let ((min_x, min_y), (max_x, max_y)) = self.bounds();
        (max_x - min_x).max(max_y - min_y)
    }

    /// Parses an SVG length attribute value as CSS pixels. Only bare numbers
    /// and the px unit convert; anything relative (%, em, ...) does not.
    fn parse_svg_pixel_length(value: &[u8]) -> Option<f32> {
        let value = std::str::from_utf8(value).ok()?.trim();
        let value = value.strip_suffix("px").unwrap_or(value).trim();
        let parsed = value.parse::<f32>().ok()?;
        if parsed.is_finite() && parsed > 0.0 {
            Some(parsed)
        } else {
            None
        }
    }

    fn process_svg_with_attributes(
        svg_content: &str,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Option<String> {
        let mut reader = quick_xml::Reader::from_str(svg_content);
        reader.config_mut().trim_text(true);
        let mut writer = Writer::new(Cursor::new(Vec::new()));
        let mut depth = 0;
        let mut root_processed = false;

        loop {
            match reader.read_event() {
                Ok(Event::Start(e)) => {
                    if depth == 0 && e.name().as_ref() == b"svg" {
                        // Process root SVG element
                        let attrs = match e.attributes().collect::<Result<Vec<_>, _>>() {
                            Ok(attrs) => attrs,
                            Err(_) => return None,
                        };

                        // without a viewBox a nested svg does not scale its
                        // content to the new width and height, so derive one
                        // from the intrinsic size the root is about to lose
                        let has_view_box = attrs.iter().any(|attr| attr.key.as_ref() == b"viewBox");
                        let intrinsic_size = |name: &[u8]| {
                            attrs
                                .iter()
                                .find(|attr| attr.key.as_ref() == name)
                                .and_then(|attr| Self::parse_svg_pixel_length(&attr.value))
                        };
                        let derived_view_box = if has_view_box {
                            None
                        } else {
                            intrinsic_size(b"width").zip(intrinsic_size(b"height")).map(
                                |(intrinsic_width, intrinsic_height)| {
                                    format!("0 0 {} {}", intrinsic_width, intrinsic_height)
                                },
                            )
                        };

                        let mut filtered_attrs = attrs;

                        // Remove existing x, y, width, height if present
                        filtered_attrs.retain(|attr| {
                            let key = attr.key.as_ref();
                            !matches!(key, b"x" | b"y" | b"width" | b"height")
                        });

                        // Create new element with all attributes
                        let mut elem = BytesStart::new("svg");

                        // Add existing attributes
                        for attr in filtered_attrs {
                            elem.push_attribute(attr);
                        }

                        // Add x, y, width, height attributes
                        elem.push_attribute(("x", x.to_string().as_str()));
                        elem.push_attribute(("y", y.to_string().as_str()));
                        elem.push_attribute(("width", width.to_string().as_str()));
                        elem.push_attribute(("height", height.to_string().as_str()));

                        if let Some(derived_view_box) = &derived_view_box {
                            elem.push_attribute(("viewBox", derived_view_box.as_str()));
                        }

                        if writer.write_event(Event::Start(elem)).is_err() {
                            return None;
                        }
                        root_processed = true;
                        depth += 1;
                    } else {
                        if writer.write_event(Event::Start(e)).is_err() {
                            return None;
                        }
                        depth += 1;
                    }
                }
                Ok(Event::End(e)) => {
                    if writer.write_event(Event::End(e)).is_err() {
                        return None;
                    }
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Ok(Event::Eof) => break,
                Ok(e) => {
                    if writer.write_event(e).is_err() {
                        return None;
                    }
                }
                Err(_) => {
                    // If parsing fails, return None
                    return None;
                }
            }
        }

        if !root_processed {
            // If no root SVG element was found, wrap the content
            return Some(format!(
                "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\">{}</svg>",
                x, y, width, height, svg_content
            ));
        }

        match String::from_utf8(writer.into_inner().into_inner()) {
            Ok(result) => Some(result),
            Err(_) => None,
        }
    }

    pub fn to_svg(&self, minify: bool) -> Svg {
        if minify {
            let mut svg = Svg::new(self.bounds());
            if let Some(background) = &self.background {
                svg.add_element(background.to_svg_element());
            }
            let rects_polygons = self
                .rectangles
                .iter()
                .map(|(_, rectangle, _)| rectangle.to_polygon())
                .collect::<Vec<_>>();
            for polygon in Polygon::merge_polygons(
                &rects_polygons
                    .iter()
                    .chain(self.polygons.iter().map(|(_, polygon, _)| polygon))
                    .collect::<Vec<_>>(),
            ) {
                svg.add_element(polygon.to_svg_element());
            }
            if let Some((image, XY(x, y), XY(width, height))) = &self.image {
                if let ImageData::Svg {
                    svg: svg_content, ..
                } = image
                {
                    if let Some(processed_svg) =
                        Self::process_svg_with_attributes(svg_content, *x, *y, *width, *height)
                    {
                        svg.add_element(Box::new(RawSvg::new(processed_svg)));
                    }
                } else {
                    svg.add_element(Box::new(Image::new(
                        *x,
                        *y,
                        *width,
                        *height,
                        image.file_url(),
                    )));
                }
            }

            svg
        } else {
            const SHAPE_TYPE_COUNT: usize = ShapeType::VARIANTS.len();
            let mut polygon_groups: [Vec<Polygon>; SHAPE_TYPE_COUNT] =
                std::array::from_fn(|_| Vec::new());
            for (_, polygon, shape_type) in &self.polygons {
                polygon_groups[*shape_type as usize].push(polygon.clone());
            }

            let mut rectangle_groups: [Vec<Rectangle>; SHAPE_TYPE_COUNT] =
                std::array::from_fn(|_| Vec::new());
            if self.rectangles.len() > 32 {
                rectangle_groups[ShapeType::Module as usize].reserve(self.rectangles.len());
            }
            for (_, rectangle, shape_type) in &self.rectangles {
                if rectangle
                    .corner_radius()
                    .iter()
                    .any(|r| r > 0.0 && r <= 0.5)
                    && let ColoringStyle::StrokeInside(_) = rectangle.coloring_style()
                {
                    polygon_groups[*shape_type as usize].push(rectangle.to_filled_polygon());
                } else {
                    rectangle_groups[*shape_type as usize].push(*rectangle);
                }
            }

            // group by external source while keeping the first appearance
            // order of each group, so the output order is deterministic
            let mut overlay_rectangle_groups = Vec::<(SourceExternal, Vec<Rectangle>)>::new();
            for (rectangle, source) in &self.overlay_rectangles {
                let source = source.to_external();
                match overlay_rectangle_groups
                    .iter_mut()
                    .find(|(group_source, _)| *group_source == source)
                {
                    Some((_, group)) => group.push(*rectangle),
                    None => overlay_rectangle_groups.push((source, vec![*rectangle])),
                }
            }

            let mut svg = Svg::new(self.bounds());
            if let Some(background) = &self.background {
                svg.add_element(background.to_svg_element());
            }
            for shape_type in ShapeType::VARIANTS {
                let index = *shape_type as usize;
                let polygons = &polygon_groups[index];
                if !polygons.is_empty() {
                    if polygons.len() == 1 {
                        svg.add_element(polygons[0].to_svg_element());
                    } else {
                        svg.add_element(Box::new(
                            Group::new().with_elements(
                                polygons
                                    .iter()
                                    .map(|polygon| polygon.to_svg_element())
                                    .collect(),
                            ),
                        ));
                    }
                }
                let rectangles = std::mem::take(&mut rectangle_groups[index]);
                if !rectangles.is_empty() {
                    if let [rectangle] = rectangles.as_slice() {
                        svg.add_element(rectangle.to_svg_element());
                    } else {
                        let mut group = Group::new();
                        group.add_element(Box::new(RectangleList(rectangles)));
                        svg.add_element(Box::new(group));
                    }
                }
            }

            if let Some((image, XY(x, y), XY(width, height))) = &self.image {
                if let ImageData::Svg {
                    svg: svg_content, ..
                } = image
                {
                    if let Some(processed_svg) =
                        Self::process_svg_with_attributes(svg_content, *x, *y, *width, *height)
                    {
                        svg.add_element(Box::new(RawSvg::new(processed_svg)));
                    }
                } else {
                    svg.add_element(Box::new(Image::new(
                        *x,
                        *y,
                        *width,
                        *height,
                        image.file_url(),
                    )));
                }
            }

            if !overlay_rectangle_groups.is_empty() {
                let mut overlay_group = Group::new();
                overlay_group.set_class("overlay".to_string());
                overlay_group.add_attribute("fill".to_string(), "none".to_string());
                for (source, rectangles) in overlay_rectangle_groups {
                    let mut group = Group::new().with_class(source.to_string());
                    group.add_element(Box::new(RectangleList(rectangles)));
                    overlay_group.add_element(Box::new(group));
                }
                svg.add_element(Box::new(overlay_group));
            }

            svg
        }
    }

    fn write_image_svg(&self, output: &mut String, assume_default_colors: bool) {
        if let Some((image, XY(x, y), XY(width, height))) = &self.image {
            if let ImageData::Svg {
                svg: svg_content, ..
            } = image
            {
                if let Some(processed_svg) =
                    Self::process_svg_with_attributes(svg_content, *x, *y, *width, *height)
                {
                    output.push_str(&processed_svg);
                }
            } else {
                Image::new(*x, *y, *width, *height, image.file_url())
                    .write_svg(output, assume_default_colors);
            }
        }
    }

    pub fn to_svg_string(&self, assume_default_colors: bool, minify: bool) -> String {
        let ((min_x, min_y), (max_x, max_y)) = self.bounds();
        let width = max_x - min_x;
        let height = max_y - min_y;

        let polygons_est: usize = self
            .polygons
            .iter()
            .map(|(_, polygon, _)| polygon.estimated_svg_len())
            .sum();
        let image_est = match &self.image {
            Some((ImageData::Svg { svg, .. }, _, _)) => svg.len() + 128,
            Some((image, _, _)) => image.file_url().len() + 96,
            None => 0,
        };
        let estimated_capacity = 160
            + polygons_est
            + self.rectangles.len() * 88
            + self.overlay_rectangles.len() * 56
            + image_est;
        let mut output = String::with_capacity(estimated_capacity);

        output.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
        write_svg_num(&mut output, min_x);
        output.push(' ');
        write_svg_num(&mut output, min_y);
        output.push(' ');
        write_svg_num(&mut output, width);
        output.push(' ');
        write_svg_num(&mut output, height);
        output.push_str("\">");

        if let Some(background) = &self.background {
            write_rectangles_svg(&[*background], &mut output, assume_default_colors);
        }

        if minify {
            let rects_polygons: Vec<Polygon> = self
                .rectangles
                .iter()
                .map(|(_, rectangle, _)| rectangle.to_polygon())
                .collect();
            let all_polygons: Vec<&Polygon> = rects_polygons
                .iter()
                .chain(self.polygons.iter().map(|(_, polygon, _)| polygon))
                .collect();
            if !all_polygons.is_empty() {
                let mut poly_writer = PolygonSvgWriter::new();
                Polygon::write_merged_polygons_svg(
                    &all_polygons,
                    &mut output,
                    assume_default_colors,
                    &mut poly_writer,
                );
            }
            self.write_image_svg(&mut output, assume_default_colors);
        } else {
            enum PolyRef<'p> {
                Borrowed(&'p Polygon),
                Owned(Polygon),
            }
            impl<'p> PolyRef<'p> {
                fn as_polygon(&self) -> &Polygon {
                    match self {
                        PolyRef::Borrowed(polygon) => polygon,
                        PolyRef::Owned(polygon) => polygon,
                    }
                }
            }

            const SHAPE_TYPE_COUNT: usize = ShapeType::VARIANTS.len();
            let mut polygon_groups: [Vec<PolyRef<'_>>; SHAPE_TYPE_COUNT] =
                std::array::from_fn(|_| Vec::new());
            let mut has_any_polygons = !self.polygons.is_empty();
            for (_, polygon, shape_type) in &self.polygons {
                polygon_groups[*shape_type as usize].push(PolyRef::Borrowed(polygon));
            }

            let mut rectangle_groups: [Vec<Rectangle>; SHAPE_TYPE_COUNT] =
                std::array::from_fn(|_| Vec::new());
            if self.rectangles.len() > 32 {
                rectangle_groups[ShapeType::Module as usize].reserve(self.rectangles.len());
            }
            for (_, rectangle, shape_type) in &self.rectangles {
                if rectangle
                    .corner_radius()
                    .iter()
                    .any(|r| r > 0.0 && r <= 0.5)
                    && let ColoringStyle::StrokeInside(_) = rectangle.coloring_style()
                {
                    polygon_groups[*shape_type as usize]
                        .push(PolyRef::Owned(rectangle.to_filled_polygon()));
                    has_any_polygons = true;
                } else {
                    rectangle_groups[*shape_type as usize].push(*rectangle);
                }
            }

            let mut poly_writer = if has_any_polygons {
                Some(PolygonSvgWriter::new())
            } else {
                None
            };

            for shape_type in ShapeType::VARIANTS {
                let index = *shape_type as usize;
                let polygons = &polygon_groups[index];
                if !polygons.is_empty() {
                    let writer = poly_writer.as_mut().unwrap();
                    if polygons.len() == 1 {
                        polygons[0].as_polygon().write_svg_direct(
                            &mut output,
                            assume_default_colors,
                            writer,
                        );
                    } else {
                        output.push_str("<g >");
                        for polygon in polygons {
                            polygon.as_polygon().write_svg_direct(
                                &mut output,
                                assume_default_colors,
                                writer,
                            );
                        }
                        output.push_str("</g>");
                    }
                }
                let rectangles = &rectangle_groups[index];
                if !rectangles.is_empty() {
                    if rectangles.len() == 1 {
                        write_rectangles_svg(rectangles, &mut output, assume_default_colors);
                    } else {
                        output.push_str("<g >");
                        write_rectangles_svg(rectangles, &mut output, assume_default_colors);
                        output.push_str("</g>");
                    }
                }
            }

            self.write_image_svg(&mut output, assume_default_colors);

            if !self.overlay_rectangles.is_empty() {
                let mut overlay_rectangle_groups = Vec::<(SourceExternal, Vec<Rectangle>)>::new();
                for (rectangle, source) in &self.overlay_rectangles {
                    let source = source.to_external();
                    match overlay_rectangle_groups
                        .iter_mut()
                        .find(|(group_source, _)| *group_source == source)
                    {
                        Some((_, group)) => group.push(*rectangle),
                        None => overlay_rectangle_groups.push((source, vec![*rectangle])),
                    }
                }
                output.push_str("<g fill=\"none\" class=\"overlay\">");
                for (source, rectangles) in overlay_rectangle_groups {
                    output.push_str("<g class=\"");
                    output.push_str(&source.to_string());
                    output.push_str("\">");
                    write_rectangles_svg(&rectangles, &mut output, assume_default_colors);
                    output.push_str("</g>");
                }
                output.push_str("</g>");
            }
        }

        output.push_str("</svg>");
        output
    }
}

#[cfg(test)]
mod tests {
    use super::ShapeCanvas;

    fn process(svg: &str) -> String {
        ShapeCanvas::process_svg_with_attributes(svg, 10.5, 12.0, 20.0, 16.0).unwrap()
    }

    #[test]
    fn svg_with_only_view_box_keeps_it() {
        let processed = process(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 446 347" fill="none"><path d="M0 0h1"/></svg>"#,
        );
        assert_eq!(
            processed,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 446 347" fill="none" x="10.5" y="12" width="20" height="16"><path d="M0 0h1"/></svg>"#,
        );
    }

    #[test]
    fn svg_with_only_width_and_height_derives_a_view_box() {
        let processed = process(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="36"><path d="M0 0h1"/></svg>"#,
        );
        assert_eq!(
            processed,
            r#"<svg xmlns="http://www.w3.org/2000/svg" x="10.5" y="12" width="20" height="16" viewBox="0 0 24 36"><path d="M0 0h1"/></svg>"#,
        );
    }

    #[test]
    fn svg_with_pixel_units_derives_a_view_box() {
        let processed = process(
            r#"<svg xmlns="http://www.w3.org/2000/svg" height="24px" width="24px" fill="red"><path d="M0 0h1"/></svg>"#,
        );
        assert_eq!(
            processed,
            r#"<svg xmlns="http://www.w3.org/2000/svg" fill="red" x="10.5" y="12" width="20" height="16" viewBox="0 0 24 24"><path d="M0 0h1"/></svg>"#,
        );
    }

    #[test]
    fn svg_with_both_keeps_the_view_box_and_replaces_the_size() {
        let processed = process(
            r#"<svg xmlns="http://www.w3.org/2000/svg" height="24px" viewBox="0 -960 960 960" width="24px"><path d="M0 0h1"/></svg>"#,
        );
        assert_eq!(
            processed,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -960 960 960" x="10.5" y="12" width="20" height="16"><path d="M0 0h1"/></svg>"#,
        );
        assert_eq!(processed.matches("viewBox").count(), 1);
    }

    #[test]
    fn svg_with_relative_size_gets_no_view_box() {
        let processed = process(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%"><path d="M0 0h1"/></svg>"#,
        );
        assert!(!processed.contains("viewBox"), "{processed}");
        assert!(processed.contains(r#"width="20""#));
    }
}
