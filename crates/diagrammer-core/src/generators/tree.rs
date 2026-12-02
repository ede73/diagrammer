use super::Generator;
use crate::ast::GraphCanvas;
use crate::layout::tree::TreeGraph;

pub struct TreeGenerator {
    pub force_radial: bool,
}

impl Generator for TreeGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        let visualizer_hint = if self.force_radial {
            Some("radial")
        } else {
            canvas
                .visualizer
                .as_deref()
                .or_else(|| canvas.layout.as_ref().and_then(|l| l.engine.as_deref()))
        };
        TreeGraph::build(canvas, visualizer_hint).render_svg()
    }
}
