use crate::ast::GraphCanvas;
use crate::generators::Generator;
use crate::layout::matrix::{render_matrix_svg, MatrixMode};

pub struct MatrixGenerator {
    pub mode: MatrixMode,
}

impl Generator for MatrixGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        render_matrix_svg(canvas, self.mode)
    }
}

