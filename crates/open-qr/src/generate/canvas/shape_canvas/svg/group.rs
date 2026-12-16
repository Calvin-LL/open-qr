use crate::generate::canvas::svg::Element;
use std::fmt::Write;

pub struct Group {
    class: Option<String>,
    elements: Vec<Box<dyn Element>>,
    attributes: Vec<(String, String)>,
}

impl Group {
    pub fn new() -> Self {
        Self {
            class: None,
            elements: Vec::new(),
            attributes: Vec::new(),
        }
    }

    pub fn set_class(&mut self, class: String) {
        self.class = Some(class);
    }

    pub fn add_element(&mut self, element: Box<dyn Element>) {
        self.elements.push(element);
    }

    pub fn add_attribute(&mut self, key: String, value: String) {
        self.attributes.push((key, value));
    }

    pub fn elements(&self) -> &[Box<dyn Element>] {
        &self.elements
    }

    pub fn with_elements(mut self, elements: Vec<Box<dyn Element>>) -> Self {
        self.elements = elements;
        self
    }

    pub fn with_class(mut self, class: String) -> Self {
        self.class = Some(class);
        self
    }
}

impl Element for Group {
    fn write_svg(&self, output: &mut String, assume_default_colors: bool) {
        output.push_str("<g ");
        let mut has_attribute = false;
        for (key, value) in &self.attributes {
            if has_attribute {
                output.push(' ');
            }
            write!(output, "{}=\"{}\"", key, value).unwrap();
            has_attribute = true;
        }
        if let Some(class) = &self.class {
            if has_attribute {
                output.push(' ');
            }
            write!(output, "class=\"{}\"", class).unwrap();
        }
        output.push('>');
        for element in &self.elements {
            element.write_svg(output, assume_default_colors);
        }
        output.push_str("</g>");
    }
}
