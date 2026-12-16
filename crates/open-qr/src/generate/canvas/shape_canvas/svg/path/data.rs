use crate::generate::canvas::svg::SvgNum;
use std::fmt::Write;

pub enum Command {
    MoveTo {
        x: f32,
        y: f32,
    },
    MoveToRel {
        x: f32,
        y: f32,
    },
    LineTo {
        x: f32,
        y: f32,
    },
    LineToRel {
        x: f32,
        y: f32,
    },
    HorizontalLineTo {
        x: f32,
    },
    HorizontalLineToRel {
        x: f32,
    },
    VerticalLineTo {
        y: f32,
    },
    VerticalLineToRel {
        y: f32,
    },
    CurveTo {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    CurveToRel {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    SmoothCurveTo {
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    SmoothCurveToRel {
        x2: f32,
        y2: f32,
        x: f32,
        y: f32,
    },
    QuadraticCurveTo {
        x1: f32,
        y1: f32,
        x: f32,
        y: f32,
    },
    QuadraticCurveToRel {
        x1: f32,
        y1: f32,
        x: f32,
        y: f32,
    },
    SmoothQuadraticCurveTo {
        x: f32,
        y: f32,
    },
    SmoothQuadraticCurveToRel {
        x: f32,
        y: f32,
    },
    ArcTo {
        rx: f32,
        ry: f32,
        x_axis_rotation: f32,
        large_arc: bool,
        sweep: bool,
        x: f32,
        y: f32,
    },
    ArcToRel {
        rx: f32,
        ry: f32,
        x_axis_rotation: f32,
        large_arc: bool,
        sweep: bool,
        x: f32,
        y: f32,
    },
    ClosePath,
}

impl Command {
    fn write_svg(&self, output: &mut String) {
        match self {
            Command::MoveTo { x, y } => {
                write!(output, "M{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::MoveToRel { x, y } => {
                write!(output, "m{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::LineTo { x, y } => {
                write!(output, "L{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::LineToRel { x, y } => {
                write!(output, "l{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::HorizontalLineTo { x } => write!(output, "H{}", SvgNum(*x)),
            Command::HorizontalLineToRel { x } => write!(output, "h{}", SvgNum(*x)),
            Command::VerticalLineTo { y } => write!(output, "V{}", SvgNum(*y)),
            Command::VerticalLineToRel { y } => write!(output, "v{}", SvgNum(*y)),
            Command::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => write!(
                output,
                "C{},{},{},{},{},{}",
                SvgNum(*x1),
                SvgNum(*y1),
                SvgNum(*x2),
                SvgNum(*y2),
                SvgNum(*x),
                SvgNum(*y)
            ),
            Command::CurveToRel {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => write!(
                output,
                "c{},{},{},{},{},{}",
                SvgNum(*x1),
                SvgNum(*y1),
                SvgNum(*x2),
                SvgNum(*y2),
                SvgNum(*x),
                SvgNum(*y)
            ),
            Command::SmoothCurveTo { x2, y2, x, y } => {
                write!(
                    output,
                    "S{},{},{},{}",
                    SvgNum(*x2),
                    SvgNum(*y2),
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::SmoothCurveToRel { x2, y2, x, y } => {
                write!(
                    output,
                    "s{},{},{},{}",
                    SvgNum(*x2),
                    SvgNum(*y2),
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::QuadraticCurveTo { x1, y1, x, y } => {
                write!(
                    output,
                    "Q{},{},{},{}",
                    SvgNum(*x1),
                    SvgNum(*y1),
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::QuadraticCurveToRel { x1, y1, x, y } => {
                write!(
                    output,
                    "q{},{},{},{}",
                    SvgNum(*x1),
                    SvgNum(*y1),
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::SmoothQuadraticCurveTo { x, y } => {
                write!(output, "T{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::SmoothQuadraticCurveToRel { x, y } => {
                write!(output, "t{},{}", SvgNum(*x), SvgNum(*y))
            }
            Command::ArcTo {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                write!(
                    output,
                    "A{},{},{},{},{},{},{}",
                    SvgNum(*rx),
                    SvgNum(*ry),
                    x_axis_rotation,
                    if *large_arc { 1 } else { 0 },
                    if *sweep { 1 } else { 0 },
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::ArcToRel {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                write!(
                    output,
                    "a{},{},{},{},{},{},{}",
                    SvgNum(*rx),
                    SvgNum(*ry),
                    x_axis_rotation,
                    if *large_arc { 1 } else { 0 },
                    if *sweep { 1 } else { 0 },
                    SvgNum(*x),
                    SvgNum(*y)
                )
            }
            Command::ClosePath => {
                output.push('z');
                Ok(())
            }
        }
        .unwrap();
    }
}

pub struct Data {
    commands: Vec<Command>,
}

impl Data {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn move_to(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::MoveTo { x, y });
        self
    }

    pub fn move_to_rel(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::MoveToRel { x, y });
        self
    }

    pub fn line_to(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::LineTo { x, y });
        self
    }

    pub fn line_to_rel(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::LineToRel { x, y });
        self
    }

    pub fn horizontal_line_to(mut self, x: f32) -> Self {
        self.commands.push(Command::HorizontalLineTo { x });
        self
    }

    pub fn horizontal_line_to_rel(mut self, x: f32) -> Self {
        self.commands.push(Command::HorizontalLineToRel { x });
        self
    }

    pub fn vertical_line_to(mut self, y: f32) -> Self {
        self.commands.push(Command::VerticalLineTo { y });
        self
    }

    pub fn vertical_line_to_rel(mut self, y: f32) -> Self {
        self.commands.push(Command::VerticalLineToRel { y });
        self
    }

    pub fn curve_to(mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> Self {
        self.commands.push(Command::CurveTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        });
        self
    }

    pub fn curve_to_rel(mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> Self {
        self.commands.push(Command::CurveToRel {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        });
        self
    }

    pub fn smooth_curve_to(mut self, x2: f32, y2: f32, x: f32, y: f32) -> Self {
        self.commands.push(Command::SmoothCurveTo { x2, y2, x, y });
        self
    }

    pub fn smooth_curve_to_rel(mut self, x2: f32, y2: f32, x: f32, y: f32) -> Self {
        self.commands
            .push(Command::SmoothCurveToRel { x2, y2, x, y });
        self
    }

    pub fn quadratic_curve_to(mut self, x1: f32, y1: f32, x: f32, y: f32) -> Self {
        self.commands
            .push(Command::QuadraticCurveTo { x1, y1, x, y });
        self
    }

    pub fn quadratic_curve_to_rel(mut self, x1: f32, y1: f32, x: f32, y: f32) -> Self {
        self.commands
            .push(Command::QuadraticCurveToRel { x1, y1, x, y });
        self
    }

    pub fn smooth_quadratic_curve_to(mut self, x: f32, y: f32) -> Self {
        self.commands.push(Command::SmoothQuadraticCurveTo { x, y });
        self
    }

    pub fn smooth_quadratic_curve_to_rel(mut self, x: f32, y: f32) -> Self {
        self.commands
            .push(Command::SmoothQuadraticCurveToRel { x, y });
        self
    }

    pub fn elliptical_arc_to(
        mut self,
        rx: f32,
        ry: f32,
        x_axis_rotation: f32,
        large_arc: bool,
        sweep: bool,
        x: f32,
        y: f32,
    ) -> Self {
        self.commands.push(Command::ArcTo {
            rx,
            ry,
            x_axis_rotation,
            large_arc,
            sweep,
            x,
            y,
        });
        self
    }

    pub fn arc_to_rel(
        mut self,
        rx: f32,
        ry: f32,
        x_axis_rotation: f32,
        large_arc: bool,
        sweep: bool,
        x: f32,
        y: f32,
    ) -> Self {
        self.commands.push(Command::ArcToRel {
            rx,
            ry,
            x_axis_rotation,
            large_arc,
            sweep,
            x,
            y,
        });
        self
    }

    pub fn close(mut self) -> Self {
        self.commands.push(Command::ClosePath);
        self
    }
}

impl Data {
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn write_svg(&self, output: &mut String) {
        for command in &self.commands {
            command.write_svg(output);
        }
    }

    pub fn to_string(&self) -> String {
        let mut output = String::new();
        self.write_svg(&mut output);
        output
    }
}
