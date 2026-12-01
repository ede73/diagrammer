use crate::ast::GraphCanvas;
use crate::generators::Generator;
use crate::layout::venn::render_venn_svg;

pub struct VennGenerator;

impl Generator for VennGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        render_venn_svg(canvas)
    }
}

