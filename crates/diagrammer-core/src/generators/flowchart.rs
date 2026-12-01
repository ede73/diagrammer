use crate::ast::GraphCanvas;
use crate::generators::Generator;
use crate::layout::flowchart::render_flowchart_svg;

pub struct FlowchartGenerator;

impl Generator for FlowchartGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        render_flowchart_svg(canvas)
    }
}

