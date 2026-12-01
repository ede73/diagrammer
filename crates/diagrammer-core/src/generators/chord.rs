use crate::ast::GraphCanvas;
use crate::generators::Generator;
use crate::layout::chord::render_chord_svg;

pub struct ChordGenerator;

impl Generator for ChordGenerator {
    fn generate(&self, canvas: &GraphCanvas) -> String {
        render_chord_svg(canvas)
    }
}

