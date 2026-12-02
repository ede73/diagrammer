import { visualizeCirclePacked } from './visualizations/visualizeCirclePacked.js';
import { visualizeGraphviz } from './visualizations/visualizeGraphviz.js';
import { visualizeRadialDendrogram } from './visualizations/visualizeRadialDendrogram.js';
import { visualizeReingoldTilford } from './visualizations/visualizeReingoldTilford.js';
import { visualizeSankey } from './visualizations/visualizeSankey.js';
import { visualizeNativeSequence } from './visualizations/visualizeNativeSequence.js';
import { visualizeLayered } from './visualizations/visualizeLayered.js';
import { visualizeSwimlane } from './visualizations/visualizeSwimlane.js';
import { visualizeTree } from './visualizations/visualizeTree.js';
import { visualizePie } from './visualizations/visualizePie.js';
import { visualizeMatrix } from './visualizations/visualizeMatrix.js';
import { visualizeVenn } from './visualizations/visualizeVenn.js';
import { visualizeChord } from './visualizations/visualizeChord.js';
import { visualizeFlowchart } from './visualizations/visualizeFlowchart.js';
import { visualizeGrid } from './visualizations/visualizeGrid.js';
import { visualizeState } from './visualizations/visualizeState.js';
import { visualizeForce } from './visualizations/visualizeForce.js';
import { visualizeMermaid } from './visualizations/visualizeMermaid.js';
export class Visualization {
    constructor(name, menuName, generator, visualization, cli, metadata = {}) {
        this.name = name;
        this.menuName = menuName;
        this.generator = generator;
        this.visualization = visualization;
        this.cli = cli;
        this.webVisualizer = visualization !== undefined || metadata.runtime === 'web' || metadata.runtime === 'wasm';
        this.family = metadata.family || generator;
        this.engine = metadata.engine || name;
        this.runtime = metadata.runtime || (visualization !== undefined ? 'web' : 'cli');
        this.description = metadata.description || '';
        this.visualizerLabel = metadata.visualizerLabel || (menuName.includes(':') ? menuName.split(':')[1].trim() : menuName);
    }
}
export function getGeneratorFamilies() {
    const families = [];
    visualizations.forEach(v => {
        if (!families.includes(v.family)) {
            families.push(v.family);
        }
    });
    return families;
}
export function getVisualizersForFamily(family) {
    return visualizations.filter(v => v.family === family);
}
let localRepoFont;
if (typeof window !== 'undefined') {
    localRepoFont = 'fonts/dejavu-sans-bold.ttf';
}
else {
    try {
        const fs = (await import('fs')).default;
        const path = (await import('path')).default;
        const cwdFont = path.resolve(process.cwd(), 'fonts/dejavu-sans-bold.ttf');
        if (fs.existsSync(cwdFont)) {
            localRepoFont = cwdFont;
        }
        else {
            const url = (await import('url')).default;
            const moduleFont = url.fileURLToPath(new URL('../fonts/dejavu-sans-bold.ttf', import.meta.url));
            if (fs.existsSync(moduleFont)) {
                localRepoFont = moduleFont;
            }
        }
    }
    catch (_) { }
}
function getLocalRepoFont() {
    return localRepoFont;
}
const _visualizations = [
    new Visualization('dot', 'Graphviz: dot (Hierarchical)', 'digraph', async (g) => {
        await visualizeGraphviz(g, 'dot');
    }, (format) => [
        'dot',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'dot', description: 'Hierarchical DAG layout' }),
    new Visualization('fdp', 'Graphviz: fdp (Force-directed)', 'digraph', async (g) => {
        await visualizeGraphviz(g, 'fdp');
    }, (format) => [
        'fdp',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'fdp', description: 'Force-directed spring model' }),
    new Visualization('neato', 'Graphviz: neato (Spring model)', 'digraph', async (g) => {
        await visualizeGraphviz(g, 'neato');
    }, (format) => [
        'neato',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'neato', description: 'Spring model layout' }),
    new Visualization('osage', 'Graphviz: osage (Pack array)', 'digraph', async (g) => {
        await visualizeGraphviz(g, 'osage');
    }, (format) => [
        'osage',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'osage', description: 'Array/pack clustered layout' }),
    new Visualization('twopi', 'Graphviz: twopi (Radial)', 'digraph', async (g) => {
        await visualizeGraphviz(g, 'twopi');
    }, (format) => [
        'twopi',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'twopi', description: 'Radial layout' }),
    new Visualization('sfdp', 'Graphviz: sfdp [CLI]', 'digraph', undefined, (format) => [
        'sfdp',
        '-q',
        `-T${format}`
    ], { family: 'Graphviz', engine: 'sfdp', description: 'Scalable force-directed (CLI only)' }),

    new Visualization('reingoldtilford', 'D3.js: Reingold-Tilford (Tree)', 'dendrogram', visualizeReingoldTilford, undefined, { family: 'D3.js', engine: 'Reingold-Tilford', description: 'Tidy tree hierarchy' }),
    new Visualization('radialdendrogram', 'D3.js: Radial Dendrogram', 'dendrogram', visualizeRadialDendrogram, undefined, { family: 'D3.js', engine: 'Radial Dendrogram', description: 'Radial circular tree' }),
    new Visualization('circlepacked', 'D3.js: Circle Packed', 'dendrogram', visualizeCirclePacked, undefined, { family: 'D3.js', engine: 'Circle Packed', description: 'Nested enclosure circles' }),

    new Visualization('native_sequence', 'Diagrammer: Native Sequence [WASM]', 'native_sequence', visualizeNativeSequence, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency vector sequence diagram' }),
    new Visualization('sankey', 'Diagrammer: Sankey Flow [WASM]', 'sankey', visualizeSankey, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency Sankey flow diagram (inline weights, CSV, JSON, XML)' }),
    new Visualization('layered', 'Diagrammer: Layered DAG [WASM]', 'layered', visualizeLayered, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency hierarchical DAG and UML flowchart engine' }),
    new Visualization('flowchart', 'Diagrammer: Flowchart (ISO 5807) [WASM]', 'flowchart', visualizeFlowchart, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency structured flowchart engine (if/else, while, do-until)' }),
    new Visualization('swimlane', 'Diagrammer: Swimlane [WASM]', 'swimlane', visualizeSwimlane, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency multi-lane process swimlane engine' }),
    new Visualization('tree', 'Diagrammer: Tree / Dendrogram [WASM]', 'tree', visualizeTree, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency tree and radial dendrogram engine' }),
    new Visualization('network_bus', 'Diagrammer: Network Bus [WASM]', 'grid', visualizeGrid, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency network architecture and multi-subnet bus engine' }),
    new Visualization('grid', 'Diagrammer: 2D Matrix Grid [WASM]', 'grid', visualizeGrid, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency 2D matrix grid engine' }),
    new Visualization('state', 'Diagrammer: State Machine [WASM]', 'state', visualizeState, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency state machine & lifecycle engine' }),
    new Visualization('force', 'Diagrammer: Force-Directed Physics [WASM]', 'force', visualizeForce, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency spring-electrical physics simulation engine' }),
    new Visualization('pie', 'Diagrammer: Pie Chart [WASM]', 'pie', visualizePie, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency pie & proportional chart engine' }),
    new Visualization('donut', 'Diagrammer: Donut Chart [WASM]', 'donut', visualizePie, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency donut ring chart with legend & callouts' }),
    new Visualization('multipie', 'Diagrammer: Multi-level Pie / Sunburst [WASM]', 'multipie', visualizePie, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency hierarchical multi-level pie / sunburst chart engine' }),
    new Visualization('matrix', 'Diagrammer: Matrix Diagram [WASM]', 'matrix', visualizeMatrix, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency relationship, RACI, and adjacency matrix engine' }),
    new Visualization('heatmap', 'Diagrammer: Heatmap Matrix [WASM]', 'heatmap', visualizeMatrix, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency data-driven heatmap matrix engine' }),
    new Visualization('venn', 'Diagrammer: Venn Diagram [WASM]', 'venn', visualizeVenn, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency 2/3/4-set and proportional Venn diagram engine' }),
    new Visualization('chord', 'Diagrammer: Chord & Circular Bundling [WASM]', 'chord', visualizeChord, undefined, { family: 'Diagrammer Native', engine: 'Rust Layout Engine', runtime: 'wasm', description: 'First-party zero-dependency weighted chord ribbon & grouped circular edge bundling engine' }),

    new Visualization('plantuml_sequence', 'PlantUML: Sequence Diagram [CLI]', 'plantuml_sequence', undefined, (format) => [
        'java',
        '-Djava.awt.headless=true',
        '-Xmx2048m',
        '-jar',
        'ext/plantuml.jar',
        `-t${format.toLocaleLowerCase()}`,
        '-p'
    ], { family: 'PlantUML', engine: 'plantuml.jar', description: 'PlantUML sequence diagram (Java CLI)' }),
    new Visualization('mermaid', 'Mermaid: Flowchart', 'mermaid', async (g) => {
        await visualizeMermaid(g);
    }, undefined, { family: 'Mermaid', engine: 'mermaid.js (Flowchart)', description: 'Mermaid flowchart in-browser' }),

    new Visualization('mermaid_state', 'Mermaid: State Diagram', 'mermaid_state', async (g) => {
        await visualizeMermaid(g);
    }, undefined, { family: 'Mermaid', engine: 'mermaid.js (State Diagram)', description: 'Mermaid state diagram in-browser' }),

    new Visualization('mermaid_class', 'Mermaid: Class Diagram', 'mermaid_class', async (g) => {
        await visualizeMermaid(g);
    }, undefined, { family: 'Mermaid', engine: 'mermaid.js (Class Diagram)', description: 'Mermaid class diagram in-browser' }),

    new Visualization('mermaid_mindmap', 'Mermaid: Mindmap', 'mermaid_mindmap', async (g) => {
        await visualizeMermaid(g);
    }, undefined, { family: 'Mermaid', engine: 'mermaid.js (Mindmap)', description: 'Mermaid mindmap in-browser' }),

    new Visualization('mermaid_er', 'Mermaid: ER Diagram', 'mermaid_er', async (g) => {
        await visualizeMermaid(g);
    }, undefined, { family: 'Mermaid', engine: 'mermaid.js (ER)', description: 'Mermaid ER diagram in-browser' }),

    new Visualization('mermaid_sequence', 'Mermaid: Sequence Diagram', 'mermaid_sequence', async (g) => {
        await visualizeMermaid(g);
    }, (format) => [
        'mmdc',
        '-e png',
        '-i-',
        '-o-'
    ], { family: 'Mermaid', engine: 'mermaid.js (Sequence)', description: 'Mermaid sequence diagram in-browser' }),

    new Visualization('cst', 'CST: Tier 1 CST (Lossless JSON)', 'cst', undefined, undefined, { family: 'CST', visualizerLabel: 'Tier 1 CST (Lossless JSON)', engine: 'Lossless CST JSON', runtime: 'wasm', description: 'Concrete Syntax Tree preserving composition (a > (b, c, d)), comments, blank lines, and indentation' }),
    new Visualization('cst2code', 'CST: CST2CODE (Code -> CST -> Diagrammer)', 'cst2code', undefined, undefined, { family: 'CST', visualizerLabel: 'CST2CODE (Lossless Diagrammer)', engine: 'Lossless CST Formatter', runtime: 'wasm', description: 'Lossless Diagrammer code emitted directly from Tier 1 CST' }),
    new Visualization('ast', 'CST: Tier 2 Desugared CST (JSON)', 'ast', undefined, undefined, { family: 'CST', visualizerLabel: 'Tier 2 Desugared CST (JSON)', engine: 'Desugared CST JSON', runtime: 'wasm', description: 'Tier 2 Desugared CST / Graph IR JSON (splayed flat edges for layout engines & 3rd-party backends)' }),
    new Visualization('ast_record', 'CST: Desugared CST Record Visualizer', 'ast_record', async (g) => {
        await visualizeGraphviz(g, 'dot');
    }, undefined, { family: 'CST', engine: 'Graphviz Dot', description: 'Tier 2 Desugared CST structure rendered as Graphviz records' }),
    new Visualization('ast2code', 'CST: Desugared -> Diagrammer', 'ast2code', undefined, undefined, { family: 'CST', visualizerLabel: 'Desugared -> Diagrammer', engine: 'Desugared Code Generator', runtime: 'wasm', description: 'Canonical Diagrammer code generated from Tier 2 Desugared CST' }),
    new Visualization('diagrammer', 'Diagrammer: Desugared -> Code [WASM]', 'diagrammer', undefined, undefined, { family: 'Diagrammer Native', visualizerLabel: 'Desugared -> Diagrammer', engine: 'Canonical Formatter', runtime: 'wasm', description: 'Canonical Diagrammer code generated from Tier 2 Desugared CST' })
];
export let visualizations = _visualizations;
export function setVisualizationsForTests(testVisualizations) {
    visualizations = testVisualizations;
}
export function resetVisualizationsForTests() {
    visualizations = _visualizations;
}
export function visualizationsToGenerators() {
    return new Map(visualizations.map((p) => {
        return [p.name.replace('_', ''), p.generator.toLowerCase()];
    }));
}
export function findGeneratorForVisualization(visualization) {
    const generator = visualizationsToGenerators().get(visualization.toLocaleLowerCase().replace('_', ''));
    if (!generator) {
        throw Error(`Cannot map visualizer (${visualization}) to a generator`);
    }
    return generator;
}
export function hasGenerator(generator) {
    return visualizations.some((p) => p.generator.toLowerCase() === generator.replace('_', '').toLowerCase());
}
export function hasVisualizer(visualizer) {
    return visualizations.some((p) => p.name.toLocaleLowerCase() === visualizer.toLowerCase());
}
