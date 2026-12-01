use crate::ast::GraphCanvas;
use crate::generators::Generator;
use crate::layout::pie::{render_pie_svg, PieStyle};

pub struct PieGenerator {
    pub style: PieStyle,
}

impl Generator for PieGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        render_pie_svg(canvas, self.style)
    }
}

