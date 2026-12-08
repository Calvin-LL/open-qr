use crate::generate::canvas::svg::Element;

pub struct RawSvg {
    content: String,
}

impl RawSvg {
    pub fn new(content: String) -> Self {
        Self { content }
    }
}

impl Element for RawSvg {
    fn write_svg(&self, output: &mut String, _: bool) {
        output.push_str(&self.content);
    }
}
