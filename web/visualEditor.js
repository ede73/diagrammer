/**
 * Visual Graph Editor for Diagrammer
 * Enables interactive graphical editing on the visualized diagram:
 * - Adding, editing, and deleting nodes
 * - Adding, editing, and deleting edges
 * - Adding, editing, and deleting groups
 * - Selecting nodes/edges by clicking directly on the SVG
 * - Modifying colors, labels/texts, and shapes
 * 
 * Pipeline:
 * [Interactive SVG Action] -> [Mutate AST] -> [AST2CODE] -> [Ace Editor Code] -> [Re-render]
 */

import { generateForVisualizer } from './parserInteractions.js';
import { getGraphText, setGraphText, parseAndRegenerate } from './editorInteractions.js';

let isVisualEditingActive = true;
let selectedElement = null; // { type: 'node' | 'edge' | 'group', id: string, data: any }

// Helper to extract all node names from AST
export function getAllNodeNames(ast) {
    const names = new Set();
    function scanContainer(container) {
        if (!container) return;
        if (container._ROOTVERTICES) {
            for (const rv of container._ROOTVERTICES) {
                if (rv.GraphVertex && rv.GraphVertex.name) {
                    names.add(rv.GraphVertex.name);
                }
            }
        }
        if (container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphVertex && obj.GraphVertex.name) {
                    names.add(obj.GraphVertex.name);
                }
                if (obj.GraphEdge) {
                    if (obj.GraphEdge.left) names.add(obj.GraphEdge.left);
                    if (obj.GraphEdge.right) names.add(obj.GraphEdge.right);
                }
                scanContainer(obj);
            }
        }
    }
    scanContainer(ast);
    return Array.from(names);
}

// Find a vertex by name inside the AST (checks _OBJECTS, _ROOTVERTICES, and nested groups)
export function findVertex(ast, name) {
    let result = null;
    function scanContainer(container) {
        if (!container) return;
        if (container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphVertex && obj.GraphVertex.name === name) {
                    if (!result) {
                        result = { ...obj.GraphVertex };
                    } else {
                        if (result.label === undefined && obj.GraphVertex.label !== undefined) result.label = obj.GraphVertex.label;
                        if (result.color === undefined && obj.GraphVertex.color !== undefined) result.color = obj.GraphVertex.color;
                        if (result.shape === undefined && obj.GraphVertex.shape !== undefined) result.shape = obj.GraphVertex.shape;
                        if (result.style === undefined && obj.GraphVertex.style !== undefined) result.style = obj.GraphVertex.style;
                        if (result.image === undefined && obj.GraphVertex.image !== undefined) result.image = obj.GraphVertex.image;
                    }
                }
                scanContainer(obj);
            }
        }
        if (container._ROOTVERTICES) {
            for (const rv of container._ROOTVERTICES) {
                if (rv.GraphVertex && rv.GraphVertex.name === name) {
                    if (!result) {
                        result = { ...rv.GraphVertex };
                    } else {
                        if (result.label === undefined && rv.GraphVertex.label !== undefined) result.label = rv.GraphVertex.label;
                        if (result.color === undefined && rv.GraphVertex.color !== undefined) result.color = rv.GraphVertex.color;
                        if (result.shape === undefined && rv.GraphVertex.shape !== undefined) result.shape = rv.GraphVertex.shape;
                        if (result.style === undefined && rv.GraphVertex.style !== undefined) result.style = rv.GraphVertex.style;
                        if (result.image === undefined && rv.GraphVertex.image !== undefined) result.image = rv.GraphVertex.image;
                    }
                }
            }
        }
    }
    scanContainer(ast);
    return result;
}

function isHexColor6(val) {
    return typeof val === 'string' && /^#[0-9a-fA-F]{6}$/.test(val.trim());
}

// Find a specific edge inside the AST by endpoints and optional identity descriptor
// target may specify { edgeIndex, pairIndex, edgeType, label }
export function findEdge(ast, left, right, target = null) {
    const matches = [];
    let globalEdgeIndex = 0;

    function scanContainer(container) {
        if (!container || !container._OBJECTS) return;
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge) {
                const idx = globalEdgeIndex++;
                if (obj.GraphEdge.left === left && obj.GraphEdge.right === right) {
                    matches.push({ edge: obj.GraphEdge, edgeIndex: idx, pairIndex: matches.length });
                }
            }
            scanContainer(obj);
        }
    }
    scanContainer(ast);

    if (matches.length === 0) return null;
    if (target) {
        if (typeof target.edgeIndex === 'number') {
            const exact = matches.find(m => m.edgeIndex === target.edgeIndex);
            if (exact) return exact.edge;
        }
        if (target.label !== undefined || target.edgeType !== undefined) {
            const byMeta = matches.find(m =>
                (target.label === undefined || (m.edge.label || '') === (target.label || '')) &&
                (target.edgeType === undefined || (m.edge.edgeType || '>') === (target.edgeType || '>'))
            );
            if (byMeta) return byMeta.edge;
        }
        if (typeof target.pairIndex === 'number' && matches[target.pairIndex]) {
            return matches[target.pairIndex].edge;
        }
    }
    return matches[0].edge;
}

// Find both the edge object and its global AST index
export function findEdgeWithIndex(ast, left, right, target = null) {
    const matches = [];
    let globalEdgeIndex = 0;

    function scanContainer(container) {
        if (!container || !container._OBJECTS) return;
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge) {
                const idx = globalEdgeIndex++;
                if (obj.GraphEdge.left === left && obj.GraphEdge.right === right) {
                    matches.push({ edge: obj.GraphEdge, edgeIndex: idx, pairIndex: matches.length });
                }
            }
            scanContainer(obj);
        }
    }
    scanContainer(ast);

    if (matches.length === 0) return null;
    if (target) {
        if (typeof target.edgeIndex === 'number') {
            const exact = matches.find(m => m.edgeIndex === target.edgeIndex);
            if (exact) return exact;
        }
        if (target.label !== undefined && target.label !== '') {
            const byLabel = matches.find(m => (m.edge.label || '').trim() === target.label.trim());
            if (byLabel) return byLabel;
        }
        if (typeof target.pairIndex === 'number' && matches[target.pairIndex]) {
            return matches[target.pairIndex];
        }
    }
    return matches[0];
}

// Parse current editor code to AST object
export async function getCurrentAst() {
    const code = getGraphText();
    const astJson = await generateForVisualizer(code, 'ast');
    return JSON.parse(astJson);
}

// Commit modified AST back into editor code and re-render
export async function commitAst(ast) {
    const astJson = JSON.stringify(ast);
    const newCode = await generateForVisualizer(astJson, 'ast2code');
    setGraphText(newCode);
    parseAndRegenerate();
    showToast('Graph updated & code regenerated');
}

// Validate a node ID identifier against diagrammer grammar rules and uniqueness
export function validateNodeId(name, currentName = null, existingNames = []) {
    if (!name || typeof name !== 'string' || !name.trim()) {
        return { valid: false, error: 'Node ID cannot be empty.' };
    }
    const raw = name;
    const clean = name.trim();
    if (/\s/.test(raw)) {
        return { valid: false, error: 'Spaces are not allowed in Node ID. (Use "Text Label" for multi-word labels).' };
    }
    if (!/^[a-zA-Z_!]/.test(clean)) {
        return { valid: false, error: 'Node ID must start with a letter, underscore, or "!". Cannot start with numbers or symbols.' };
    }
    if (!/^[a-zA-Z_!][a-zA-Z0-9_!:]*$/.test(clean)) {
        return { valid: false, error: 'Node ID can only contain letters, numbers, underscores, and "!".' };
    }
    if (currentName && clean !== currentName && existingNames.includes(clean)) {
        return { valid: false, error: `Node ID "${clean}" is already taken! Please choose a unique name.` };
    }
    return { valid: true, error: null };
}

// Show a sleek non-intrusive notification (blue for success/info, red for errors)
export function showToast(message, isError = false) {
    let toast = document.getElementById('visual-editor-toast');
    if (!toast) {
        toast = document.createElement('div');
        toast.id = 'visual-editor-toast';
        toast.className = 'visual-editor-toast';
        document.body.appendChild(toast);
    }
    toast.textContent = message;
    if (isError) {
        toast.classList.add('is-error');
    } else {
        toast.classList.remove('is-error');
    }
    toast.classList.add('is-visible');
    if (window._toastTimeout) clearTimeout(window._toastTimeout);
    window._toastTimeout = setTimeout(() => {
        toast.classList.remove('is-visible');
    }, isError ? 3500 : 2200);
}

// =============================================================================
// Core AST Mutation Operations
// =============================================================================

export async function saveNode(oldName, newName, updates = {}) {
    if (!oldName) return false;
    const cleanOld = oldName.trim();
    const cleanNew = (newName || oldName).trim();
    const isRenaming = cleanNew && cleanNew !== cleanOld;

    const ast = await getCurrentAst();
    const allNames = getAllNodeNames(ast);

    if (isRenaming) {
        const validation = validateNodeId(cleanNew, cleanOld, allNames);
        if (!validation.valid) {
            showToast(validation.error, true);
            return false;
        }
    }

    const targetName = isRenaming ? cleanNew : cleanOld;
    let foundInObjects = false;

    function mutateContainer(container) {
        if (!container) return;

        // 1. Rename edges if renaming
        if (isRenaming && container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphEdge) {
                    if (obj.GraphEdge.left === cleanOld) obj.GraphEdge.left = cleanNew;
                    if (obj.GraphEdge.right === cleanOld) obj.GraphEdge.right = cleanNew;
                }
            }
        }

        // 2. Update vertices in _OBJECTS
        if (container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphVertex && (obj.GraphVertex.name === cleanOld || obj.GraphVertex.name === targetName)) {
                    foundInObjects = true;
                    if (isRenaming) obj.GraphVertex.name = cleanNew;
                    if (updates.label !== undefined) {
                        if (updates.label) obj.GraphVertex.label = updates.label;
                        else delete obj.GraphVertex.label;
                    }
                    if (updates.color !== undefined) {
                        if (updates.color) obj.GraphVertex.color = updates.color;
                        else delete obj.GraphVertex.color;
                    }
                    if (updates.shape !== undefined) {
                        if (updates.shape) obj.GraphVertex.shape = updates.shape;
                        else delete obj.GraphVertex.shape;
                    }
                    if (updates.style !== undefined) {
                        if (updates.style) obj.GraphVertex.style = updates.style;
                        else delete obj.GraphVertex.style;
                    }
                }
                mutateContainer(obj);
            }
        }

        // 3. Update vertices in _ROOTVERTICES
        if (container._ROOTVERTICES) {
            for (const rv of container._ROOTVERTICES) {
                if (rv.GraphVertex && (rv.GraphVertex.name === cleanOld || rv.GraphVertex.name === targetName)) {
                    if (isRenaming) rv.GraphVertex.name = cleanNew;
                    if (updates.label !== undefined) {
                        if (updates.label) rv.GraphVertex.label = updates.label;
                        else delete rv.GraphVertex.label;
                    }
                    if (updates.color !== undefined) {
                        if (updates.color) rv.GraphVertex.color = updates.color;
                        else delete rv.GraphVertex.color;
                    }
                    if (updates.shape !== undefined) {
                        if (updates.shape) rv.GraphVertex.shape = updates.shape;
                        else delete rv.GraphVertex.shape;
                    }
                    if (updates.style !== undefined) {
                        if (updates.style) rv.GraphVertex.style = updates.style;
                        else delete rv.GraphVertex.style;
                    }
                }
            }
        }
    }

    mutateContainer(ast);

    // If node was not in _OBJECTS, add it to ast._OBJECTS
    if (!foundInObjects) {
        if (!ast._OBJECTS) ast._OBJECTS = [];
        const newVertex = {
            GraphVertex: {
                name: targetName,
                label: updates.label || undefined,
                color: updates.color || undefined,
                shape: updates.shape || undefined,
                style: updates.style || undefined
            }
        };
        ast._OBJECTS.unshift(newVertex);
    }

    await commitAst(ast);
    return true;
}

export async function addNode(name, label, color, shape) {
    if (!name || !name.trim()) return;
    const cleanName = name.trim();
    const ast = await getCurrentAst();
    
    // Check if node already exists
    const existing = findVertex(ast, cleanName);
    if (existing) {
        await updateNode(cleanName, {
            label: label && label.trim() ? label.trim() : undefined,
            color: color && color.trim() ? color.trim() : undefined,
            shape: shape && shape.trim() ? shape.trim() : undefined
        });
        return;
    }

    const allNames = getAllNodeNames(ast);
    const validation = validateNodeId(cleanName, null, allNames);
    if (!validation.valid) {
        showToast(validation.error, true);
        return;
    }

    const newVertex = {
        GraphVertex: {
            name: cleanName,
            label: label && label.trim() ? label.trim() : cleanName,
            color: color && color.trim() ? color.trim() : undefined,
            shape: shape && shape.trim() ? shape.trim() : undefined
        }
    };
    if (!ast._OBJECTS) ast._OBJECTS = [];
    ast._OBJECTS.push(newVertex);
    await commitAst(ast);
}

export async function updateNode(name, updates) {
    return await saveNode(name, name, updates);
}

export async function deleteNode(name) {
    const ast = await getCurrentAst();
    
    function purgeContainer(container) {
        if (!container) return;
        if (container._ROOTVERTICES) {
            container._ROOTVERTICES = container._ROOTVERTICES.filter(rv => !rv.GraphVertex || rv.GraphVertex.name !== name);
        }
        if (container._OBJECTS) {
            const res = [];
            for (const obj of container._OBJECTS) {
                if (obj.GraphVertex && obj.GraphVertex.name === name) {
                    continue; // purge vertex
                }
                if (obj.GraphEdge && (obj.GraphEdge.left === name || obj.GraphEdge.right === name)) {
                    continue; // purge incident edge
                }
                purgeContainer(obj);
                res.push(obj);
            }
            container._OBJECTS = res;
        }
    }

    purgeContainer(ast);
    await commitAst(ast);
    closeInspector();
}

export async function addEdge(left, right, edgeType = '>', label, color) {
    if (!left || !right) return;
    const cleanLeft = left.trim();
    const cleanRight = right.trim();
    const ast = await getCurrentAst();

    const newEdge = {
        GraphEdge: {
            edgeType: edgeType || '>',
            left: cleanLeft,
            right: cleanRight,
            label: label && label.trim() ? label.trim() : undefined,
            color: color && color.trim() ? color.trim() : undefined
        }
    };
    ast._OBJECTS.push(newEdge);
    await commitAst(ast);
}

export async function updateEdge(left, right, updates, target = null) {
    const ast = await getCurrentAst();
    const e = findEdge(ast, left, right, target);
    if (!e) return;

    if (updates.label !== undefined) e.label = updates.label || undefined;
    if (updates.color !== undefined) e.color = updates.color || undefined;
    if (updates.edgeType !== undefined) e.edgeType = updates.edgeType || '>';

    await commitAst(ast);
}

export async function deleteEdge(left, right, target = null) {
    const ast = await getCurrentAst();
    const match = findEdgeWithIndex(ast, left, right, target);
    if (!match) return;
    const targetEdgeIndex = match.edgeIndex;

    let currentEdgeIndex = 0;
    function filterContainer(container) {
        if (!container || !container._OBJECTS) return;
        const res = [];
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge) {
                const idx = currentEdgeIndex++;
                if (idx === targetEdgeIndex) {
                    continue; // delete ONLY the targeted single edge
                }
            }
            filterContainer(obj);
            res.push(obj);
        }
        container._OBJECTS = res;
    }

    filterContainer(ast);
    await commitAst(ast);
    closeInspector();
}

export async function reverseEdge(left, right, target = null) {
    const ast = await getCurrentAst();
    const e = findEdge(ast, left, right, target);
    if (!e) return;
    const oldLeft = e.left;
    const oldRight = e.right;
    e.left = oldRight;
    e.right = oldLeft;
    await commitAst(ast);
    closeInspector();
    showToast(`Reversed edge: ${oldRight} -> ${oldLeft}`);
}

export async function renameNode(oldName, newName) {
    if (!oldName || !newName) return;
    const cleanOld = oldName.trim();
    const cleanNew = newName.trim();
    if (cleanOld === cleanNew) return;

    const success = await saveNode(cleanOld, cleanNew, {});
    if (success) {
        closeInspector();
        showToast(`Renamed node '${cleanOld}' to '${cleanNew}'`);
    }
}

export function getNodeEdges(ast, nodeName) {
    const edges = [];
    let globalEdgeIndex = 0;
    function scan(container) {
        if (!container || !container._OBJECTS) return;
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge) {
                const idx = globalEdgeIndex++;
                if (obj.GraphEdge.left === nodeName || obj.GraphEdge.right === nodeName) {
                    edges.push({ ...obj.GraphEdge, edgeIndex: idx });
                }
            }
            scan(obj);
        }
    }
    scan(ast);
    return edges;
}

export async function addGroup(groupName, label, color) {
    return addGroupWithNode(groupName, label, color, null);
}

export async function addGroupWithNode(groupName, label, color, initialNodeName = null) {
    if (!groupName || !groupName.trim()) return;
    const cleanName = groupName.trim();
    const ast = await getCurrentAst();

    const objects = [];
    const rootVertices = [];
    if (initialNodeName && initialNodeName.trim()) {
        const cleanNode = initialNodeName.trim();
        const v = {
            GraphVertex: {
                name: cleanNode
            }
        };
        objects.push(v);
        rootVertices.push(v);
    }

    const newGroup = {
        __PSEUDOTYPE: 'GraphGroup',
        name: cleanName,
        label: label && label.trim() ? label.trim() : cleanName,
        color: color && color.trim() ? color.trim() : undefined,
        _ROOTVERTICES: rootVertices,
        defaults: {},
        equal: [],
        _OBJECTS: objects,
        isInnerGraph: false
    };
    if (!ast._OBJECTS) ast._OBJECTS = [];
    ast._OBJECTS.push(newGroup);
    await commitAst(ast);
}

// =============================================================================
// Interactive Inspector UI & SVG Click Handling
// =============================================================================

export function initVisualEditor() {
    const graphContainer = document.getElementById('diagrammer-graph');
    if (!graphContainer) return;

    // Listen for clicks inside rendered SVG
    graphContainer.removeEventListener('click', handleGraphClick);
    graphContainer.addEventListener('click', handleGraphClick);
    graphContainer.removeEventListener('dblclick', handleGraphDblClick);
    graphContainer.addEventListener('dblclick', handleGraphDblClick);

    // Create Inspector Bar if not existing
    ensureInspectorBar();
}

function handleGraphDblClick(e) {
    if (!isVisualEditingActive) return;
    if (window.__isGraphPanning) return;
    const graphContainer = document.getElementById('diagrammer-graph');
    if (e.target === graphContainer || (e.target.tagName && e.target.tagName.toLowerCase() === 'svg')) {
        promptAddNode();
    }
}

// =============================================================================
// Connect Mode (Touch / Click Source -> Target)
// =============================================================================
let isConnectMode = false;
let connectSourceNode = null;

export function startConnectMode(sourceNode = null) {
    isConnectMode = true;
    connectSourceNode = sourceNode || null;
    closeInspector();
    clearHighlights();

    if (sourceNode) {
        const escaped = (typeof CSS !== 'undefined' && CSS.escape) ? CSS.escape(sourceNode) : sourceNode.replace(/["\\]/g, '\\$&');
        const el = document.querySelector(`[data-node-name="${escaped}"], [id="node-${escaped}"]`);
        if (el) el.classList.add('visual-selected-node');
    }

    showConnectBanner();
}

export function cancelConnectMode() {
    isConnectMode = false;
    connectSourceNode = null;
    clearHighlights();
    hideConnectBanner();
}

function showConnectBanner() {
    let banner = document.getElementById('visual-connect-banner');
    if (!banner) {
        banner = document.createElement('div');
        banner.id = 'visual-connect-banner';
        banner.className = 'visual-connect-banner';
        const previewPane = document.querySelector('.preview-pane');
        if (previewPane) previewPane.appendChild(banner);
    }
    banner.classList.remove('is-hidden');
    banner.innerHTML = '';

    const iconSpan = document.createElement('span');
    iconSpan.className = 'connect-banner-icon';
    iconSpan.textContent = '🔗';

    const textSpan = document.createElement('span');
    textSpan.className = 'connect-banner-text';
    if (connectSourceNode) {
        textSpan.appendChild(document.createTextNode('Source: '));
        const srcB = document.createElement('b');
        srcB.textContent = connectSourceNode;
        textSpan.appendChild(srcB);
        textSpan.appendChild(document.createTextNode(' \u2192 Tap/click '));
        const tgtB = document.createElement('b');
        tgtB.textContent = 'Target node';
        textSpan.appendChild(tgtB);
    } else {
        textSpan.appendChild(document.createTextNode('Tap or click '));
        const srcB = document.createElement('b');
        srcB.textContent = 'Source node';
        textSpan.appendChild(srcB);
        textSpan.appendChild(document.createTextNode('...'));
    }

    const cancelBtn = document.createElement('button');
    cancelBtn.type = 'button';
    cancelBtn.className = 'connect-banner-cancel-btn';
    cancelBtn.textContent = 'Cancel';
    cancelBtn.addEventListener('click', () => cancelConnectMode());

    banner.appendChild(iconSpan);
    banner.appendChild(textSpan);
    banner.appendChild(cancelBtn);
}

function hideConnectBanner() {
    const banner = document.getElementById('visual-connect-banner');
    if (banner) banner.classList.add('is-hidden');
}

function handleGraphClick(e) {
    if (!isVisualEditingActive) return;
    if (window.__isGraphPanning) return;
    const graphContainer = document.getElementById('diagrammer-graph');

    // Handle interactive Connect Mode
    if (isConnectMode) {
        const nodeEl = e.target.closest('.dl-node, .ds-node, .dt-node, .grid-node, [data-node-name], g.node, [id^="node-"]');
        if (nodeEl) {
            e.stopPropagation();
            const nodeName = extractNodeName(nodeEl);
            if (nodeName) {
                if (!connectSourceNode) {
                    connectSourceNode = nodeName;
                    nodeEl.classList.add('visual-selected-node');
                    showConnectBanner();
                    showToast(`Selected '${nodeName}'. Now tap target node.`);
                } else if (connectSourceNode === nodeName) {
                    showToast('Source and target cannot be the same node');
                } else {
                    const from = connectSourceNode;
                    const to = nodeName;
                    cancelConnectMode();
                    addEdge(from, to, '>');
                    showToast(`Connected ${from} -> ${to}`);
                }
                return;
            }
        } else {
            // Tapping background cancels connect mode
            cancelConnectMode();
            return;
        }
    }

    // Check if clicked a node
    const nodeEl = e.target.closest('.dl-node, .ds-node, .dt-node, .grid-node, [data-node-name], g.node, [id^="node-"]');
    if (nodeEl) {
        e.stopPropagation();
        const nodeName = extractNodeName(nodeEl);
        if (nodeName) {
            selectNode(nodeName, nodeEl);
            return;
        }
    }

    // Check if clicked an edge
    const edgeEl = e.target.closest('.dl-edge, .dl-edge-path, .ds-edge, .sw-edge-path, path.dt-edge, line.dforce-edge, [data-edge-left], g.edge, g.edgePath');
    if (edgeEl) {
        e.stopPropagation();
        const edgeInfo = extractEdgeInfo(edgeEl);
        if (edgeInfo) {
            selectEdge(edgeInfo.left, edgeInfo.right, edgeEl, {
                pairIndex: edgeInfo.pairIndex,
                label: edgeInfo.label,
                edgeIndex: edgeInfo.edgeIndex
            });
            return;
        }
    }

    // Clicked background -> clear selection
    if (e.target === graphContainer || (e.target.tagName && e.target.tagName.toLowerCase() === 'svg') || e.target.classList.contains('graph-viewport')) {
        closeInspector();
    }
}

function extractNodeName(el) {
    if (el.dataset && el.dataset.nodeName) return el.dataset.nodeName;
    if (el.id && el.id.startsWith('node-')) return el.id.replace('node-', '');
    
    // Mermaid node IDs: flowchart-nodeName-123
    if (el.id && el.id.startsWith('flowchart-')) {
        const parts = el.id.split('-');
        if (parts.length >= 3) return parts[1];
    }

    // Graphviz or Mermaid title tag
    const title = el.querySelector('title');
    if (title && title.textContent) return title.textContent.trim();

    // Text content fallback
    const textEl = el.querySelector('text');
    if (textEl && textEl.textContent) return textEl.textContent.trim();

    return null;
}

function extractEdgeEndpoints(el) {
    const parentG = el.closest('[data-edge-left]') || el;
    if (parentG.dataset && parentG.dataset.edgeLeft && parentG.dataset.edgeRight) {
        const edgeIndex = parentG.dataset.edgeIndex !== undefined ? parseInt(parentG.dataset.edgeIndex, 10) : undefined;
        return {
            left: parentG.dataset.edgeLeft,
            right: parentG.dataset.edgeRight,
            edgeIndex: Number.isNaN(edgeIndex) ? undefined : edgeIndex
        };
    }

    // Check Graphviz edge title: e.g. "a->b" or "a>b"
    const title = el.querySelector('title') || (el.parentElement && el.parentElement.querySelector('title'));
    if (title && title.textContent) {
        const parts = title.textContent.split(/->|>|--/);
        if (parts.length >= 2) {
            return { left: parts[0].trim(), right: parts[1].trim() };
        }
    }
    return null;
}

function extractEdgeInfo(el) {
    const base = extractEdgeEndpoints(el);
    if (!base) return null;

    const textEl = el.querySelector('text') || (el.parentElement && el.parentElement.querySelector('text'));
    const label = textEl && textEl.textContent ? textEl.textContent.trim() : undefined;

    // Determine occurrence index among parallel edges sharing the same endpoints
    let pairIndex = 0;
    const graphContainer = document.getElementById('diagrammer-graph');
    if (graphContainer) {
        const edgeSelector = '.dl-edge, .dl-edge-path, .ds-edge, .sw-edge-path, path.dt-edge, line.dforce-edge, [data-edge-left], g.edge, g.edgePath';
        const allEdgeEls = Array.from(graphContainer.querySelectorAll(edgeSelector));
        let seen = 0;
        for (const candidate of allEdgeEls) {
            if (candidate === el) {
                pairIndex = seen;
                break;
            }
            const candBase = extractEdgeEndpoints(candidate);
            if (candBase && candBase.left === base.left && candBase.right === base.right) {
                seen++;
            }
        }
    }

    return { ...base, pairIndex, label };
}

async function selectNode(name, element) {
    clearHighlights();
    selectedElement = { type: 'node', id: name, element };
    if (element) {
        element.classList.add('visual-selected-node');
    }

    const ast = await getCurrentAst();
    const v = findVertex(ast, name) || { name, label: undefined };
    const allNodes = getAllNodeNames(ast).filter(n => n !== name);

    await showNodeInspector(v, allNodes);
}

async function selectEdge(left, right, element, target = null) {
    clearHighlights();
    selectedElement = { type: 'edge', id: `${left}->${right}`, element, left, right, target };
    if (element) {
        element.classList.add('visual-selected-edge');
    }

    const ast = await getCurrentAst();
    const match = findEdgeWithIndex(ast, left, right, target);
    const e = match ? match.edge : { left, right, edgeType: '>' };
    const edgeTarget = match
        ? { edgeIndex: match.edgeIndex, pairIndex: match.pairIndex, edgeType: e.edgeType, label: e.label }
        : target;
    showEdgeInspector(e, edgeTarget);
}

function clearHighlights() {
    document.querySelectorAll('.visual-selected-node').forEach(el => el.classList.remove('visual-selected-node'));
    document.querySelectorAll('.visual-selected-edge').forEach(el => el.classList.remove('visual-selected-edge'));
    selectedElement = null;
}

function ensureInspectorBar() {
    let bar = document.getElementById('visual-inspector-panel');
    if (!bar) {
        bar = document.createElement('div');
        bar.id = 'visual-inspector-panel';
        bar.className = 'visual-inspector-panel is-hidden';
        
        const previewPane = document.querySelector('.preview-pane');
        if (previewPane) {
            previewPane.appendChild(bar);
        }
    }
    return bar;
}

export function closeInspector() {
    clearHighlights();
    const bar = document.getElementById('visual-inspector-panel');
    if (bar) {
        bar.classList.add('is-hidden');
        bar.innerHTML = '';
    }
}

async function showNodeInspector(vertex, otherNodes) {
    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    const ast = await getCurrentAst();
    const connectedEdges = getNodeEdges(ast, vertex.name);

    const shapeOptions = ['box', 'roundedbox', 'circle', 'diamond', 'database', 'cloud', 'actor', 'condition', 'dots', 'document'];

    // Static skeleton only — NO diagram data interpolated into innerHTML
    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge">Node</span>
            <span class="inspector-title" id="inspector-node-title"></span>
            <button type="button" class="inspector-close-btn" id="inspector-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Node ID (Name):</label>
                <div style="display: flex; gap: 6px;">
                    <input type="text" id="inspector-node-name" autocomplete="off" spellcheck="false" />
                    <button type="button" class="inspector-btn inspector-btn-rename" id="inspector-node-rename-btn">Rename</button>
                </div>
                <div class="inspector-validation-error" id="inspector-name-error"></div>
            </div>
            <div class="inspector-field">
                <label>Text Label:</label>
                <input type="text" id="inspector-node-label" />
            </div>
            <div class="inspector-field">
                <label>Color:</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-node-color" value="#3b82f6" />
                    <input type="text" id="inspector-node-color-text" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-field">
                <label>Shape:</label>
                <select id="inspector-node-shape">
                    <option value="">(default)</option>
                </select>
            </div>
            <div class="inspector-actions">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-node-save-btn">Save Changes</button>
                <button type="button" class="inspector-btn inspector-btn-danger" id="inspector-node-del-btn">Delete Node</button>
            </div>
            <div class="inspector-field" style="margin-top: 4px;">
                <label id="inspector-edges-count-label"></label>
                <div class="inspector-edge-list" id="inspector-edge-list"></div>
            </div>
            <div style="margin-top: 4px;">
                <button type="button" class="inspector-connect-mode-btn" id="inspector-start-connect-btn">🔗 Tap/Click Target on Graph to Connect &rarr;</button>
            </div>
            <div class="inspector-connect-row" id="inspector-connect-row" style="display: none;">
                <label>Quick Link:</label>
                <select id="inspector-connect-target"></select>
                <select id="inspector-connect-type">
                    <option value=">">&gt; (directed)</option>
                    <option value="->">-&gt; (dashed)</option>
                    <option value=".>">.&gt; (dotted)</option>
                    <option value="<>">&lt;&gt; (dual)</option>
                </select>
                <button type="button" class="inspector-btn inspector-btn-connect" id="inspector-connect-btn">+ Link</button>
            </div>
        </div>
    `;

    // Populate all dynamic diagram fields safely via DOM properties
    const titleEl = document.getElementById('inspector-node-title');
    const closeBtn = document.getElementById('inspector-close-btn');
    const nameInput = document.getElementById('inspector-node-name');
    const renameBtn = document.getElementById('inspector-node-rename-btn');
    const nameErrorEl = document.getElementById('inspector-name-error');
    const labelInput = document.getElementById('inspector-node-label');
    const colorPicker = document.getElementById('inspector-node-color');
    const colorText = document.getElementById('inspector-node-color-text');
    const shapeSelect = document.getElementById('inspector-node-shape');
    const saveBtn = document.getElementById('inspector-node-save-btn');
    const delBtn = document.getElementById('inspector-node-del-btn');
    const edgesCountLabel = document.getElementById('inspector-edges-count-label');
    const edgeListEl = document.getElementById('inspector-edge-list');
    const connectRow = document.getElementById('inspector-connect-row');
    const connectTargetSelect = document.getElementById('inspector-connect-target');
    const connectBtn = document.getElementById('inspector-connect-btn');
    const startConnectBtn = document.getElementById('inspector-start-connect-btn');

    if (titleEl) titleEl.textContent = vertex.name;
    if (closeBtn) closeBtn.addEventListener('click', () => closeInspector());

    nameInput.value = vertex.name;
    labelInput.value = vertex.label !== undefined ? vertex.label : '';
    labelInput.placeholder = vertex.name;
    colorPicker.value = isHexColor6(vertex.color) ? vertex.color.trim() : '#3b82f6';
    colorText.value = vertex.color || '';

    for (const s of shapeOptions) {
        const opt = document.createElement('option');
        opt.value = s;
        opt.textContent = s;
        if (vertex.shape === s) opt.selected = true;
        shapeSelect.appendChild(opt);
    }
    if (vertex.shape && !shapeOptions.includes(vertex.shape)) {
        const customOpt = document.createElement('option');
        customOpt.value = vertex.shape;
        customOpt.textContent = vertex.shape;
        customOpt.selected = true;
        shapeSelect.appendChild(customOpt);
    }

    if (edgesCountLabel) edgesCountLabel.textContent = `Connected Edges (${connectedEdges.length}):`;
    if (edgeListEl) {
        if (connectedEdges.length === 0) {
            const emptyDiv = document.createElement('div');
            emptyDiv.className = 'inspector-empty-edges';
            emptyDiv.textContent = 'No edges connected yet';
            edgeListEl.appendChild(emptyDiv);
        } else {
            for (const e of connectedEdges) {
                const itemDiv = document.createElement('div');
                itemDiv.className = 'inspector-edge-item';

                const infoSpan = document.createElement('span');
                const isOutgoing = e.left === vertex.name;
                infoSpan.appendChild(document.createTextNode(isOutgoing ? '\u2192 to ' : '\u2190 from '));
                const peerB = document.createElement('b');
                peerB.textContent = isOutgoing ? e.right : e.left;
                infoSpan.appendChild(peerB);
                infoSpan.appendChild(document.createTextNode(' '));

                const metaSmall = document.createElement('small');
                const typeStr = e.edgeType || '>';
                metaSmall.textContent = e.label ? `(${typeStr}: ${e.label})` : `(${typeStr})`;
                infoSpan.appendChild(metaSmall);

                const edgeDelBtn = document.createElement('button');
                edgeDelBtn.type = 'button';
                edgeDelBtn.className = 'inspector-edge-del-btn';
                edgeDelBtn.title = 'Delete edge';
                edgeDelBtn.textContent = '\u00d7';
                edgeDelBtn.dataset.edgeIndex = String(e.edgeIndex);
                edgeDelBtn.addEventListener('click', () => {
                    deleteEdge(e.left, e.right, {
                        edgeIndex: e.edgeIndex,
                        edgeType: e.edgeType,
                        label: e.label
                    });
                });

                itemDiv.appendChild(infoSpan);
                itemDiv.appendChild(edgeDelBtn);
                edgeListEl.appendChild(itemDiv);
            }
        }
    }

    if (otherNodes.length > 0 && connectRow && connectTargetSelect) {
        connectRow.style.display = '';
        for (const n of otherNodes) {
            const opt = document.createElement('option');
            opt.value = n;
            opt.textContent = n;
            connectTargetSelect.appendChild(opt);
        }
    }

    function checkNameValidity() {
        const val = nameInput.value;
        const res = validateNodeId(val, vertex.name, otherNodes);
        if (!res.valid) {
            nameInput.classList.add('is-invalid');
            if (nameErrorEl) {
                nameErrorEl.textContent = res.error;
                nameErrorEl.classList.add('is-visible');
            }
            renameBtn.disabled = true;
            return false;
        } else {
            nameInput.classList.remove('is-invalid');
            if (nameErrorEl) {
                nameErrorEl.textContent = '';
                nameErrorEl.classList.remove('is-visible');
            }
            renameBtn.disabled = (val.trim() === vertex.name);
            return true;
        }
    }

    nameInput.oninput = checkNameValidity;
    nameInput.onkeydown = (e) => {
        if (e.key === ' ') {
            e.preventDefault();
            if (nameErrorEl) {
                nameErrorEl.textContent = 'Spaces are not allowed in Node ID. (Use "Text Label" below for multi-word display text).';
                nameErrorEl.classList.add('is-visible');
            }
            showToast('Spaces are not allowed in Node ID (use Text Label for spaces)', true);
        }
    };

    colorPicker.oninput = () => { colorText.value = colorPicker.value; };
    colorText.oninput = () => {
        if (colorText.value.startsWith('#') && colorText.value.length === 7) {
            colorPicker.value = colorText.value;
        }
    };

    renameBtn.onclick = async () => {
        if (!checkNameValidity()) {
            const val = nameInput.value;
            const res = validateNodeId(val, vertex.name, otherNodes);
            showToast(res.error, true);
            return;
        }
        const newName = nameInput.value.trim();
        if (newName && newName !== vertex.name) {
            const success = await saveNode(vertex.name, newName, {});
            if (success) {
                const oldName = vertex.name;
                vertex.name = newName;
                const titleEl = bar.querySelector('.inspector-title');
                if (titleEl) titleEl.textContent = vertex.name;
                const idx = otherNodes.indexOf(newName);
                if (idx !== -1) otherNodes.splice(idx, 1);
                otherNodes.push(oldName);
                checkNameValidity();
                showToast(`Renamed node '${oldName}' to '${vertex.name}'`);
            }
        }
    };

    saveBtn.onclick = async () => {
        const newName = nameInput.value.trim();
        if (newName && newName !== vertex.name) {
            if (!checkNameValidity()) {
                const res = validateNodeId(nameInput.value, vertex.name, otherNodes);
                showToast(res.error, true);
                return;
            }
        }
        const success = await saveNode(vertex.name, newName || vertex.name, {
            label: labelInput.value.trim() || undefined,
            color: colorText.value.trim() || undefined,
            shape: shapeSelect.value || undefined
        });
        if (success) {
            if (newName && newName !== vertex.name) {
                const oldName = vertex.name;
                vertex.name = newName;
                const idx = otherNodes.indexOf(newName);
                if (idx !== -1) otherNodes.splice(idx, 1);
                otherNodes.push(oldName);
            }
            const titleEl = bar.querySelector('.inspector-title');
            if (titleEl) titleEl.textContent = vertex.name;
            checkNameValidity();
            showToast(`Updated node '${vertex.name}'`);
        }
    };

    delBtn.onclick = () => {
        if (confirm(`Delete node '${vertex.name}' and all its connected edges?`)) {
            deleteNode(vertex.name);
        }
    };

    if (startConnectBtn) {
        startConnectBtn.onclick = () => {
            startConnectMode(vertex.name);
        };
    }

    if (connectBtn) {
        connectBtn.onclick = () => {
            const targetSelect = document.getElementById('inspector-connect-target');
            const typeSelect = document.getElementById('inspector-connect-type');
            if (targetSelect && typeSelect) {
                addEdge(vertex.name, targetSelect.value, typeSelect.value);
            }
        };
    }
}

function showEdgeInspector(edge, edgeTarget = null) {
    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    const edgeTypes = [
        { val: '>', label: '> (solid directed)' },
        { val: '->', label: '-> (dashed)' },
        { val: '.>', label: '.> (dotted)' },
        { val: '<>', label: '<> (bidirectional)' },
        { val: '-', label: '- (solid line)' },
        { val: '--', label: '-- (dashed line)' }
    ];

    // Static skeleton only — NO diagram data interpolated into innerHTML
    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge">Edge</span>
            <span class="inspector-title" id="inspector-edge-title"></span>
            <button type="button" class="inspector-close-btn" id="inspector-edge-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Edge Label / Message:</label>
                <input type="text" id="inspector-edge-label" placeholder="Edge label..." />
            </div>
            <div class="inspector-field">
                <label>Color:</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-edge-color" value="#64748b" />
                    <input type="text" id="inspector-edge-color-text" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-field">
                <label>Arrowhead Type:</label>
                <select id="inspector-edge-type"></select>
            </div>
            <div class="inspector-actions">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-edge-save-btn">Save</button>
                <button type="button" class="inspector-btn inspector-btn-reverse" id="inspector-edge-rev-btn">&harr; Reverse</button>
                <button type="button" class="inspector-btn inspector-btn-danger" id="inspector-edge-del-btn">Delete</button>
            </div>
        </div>
    `;

    const titleEl = document.getElementById('inspector-edge-title');
    const closeBtn = document.getElementById('inspector-edge-close-btn');
    const labelInput = document.getElementById('inspector-edge-label');
    const colorPicker = document.getElementById('inspector-edge-color');
    const colorText = document.getElementById('inspector-edge-color-text');
    const typeSelect = document.getElementById('inspector-edge-type');
    const saveBtn = document.getElementById('inspector-edge-save-btn');
    const revBtn = document.getElementById('inspector-edge-rev-btn');
    const delBtn = document.getElementById('inspector-edge-del-btn');

    if (titleEl) titleEl.textContent = `${edge.left} \u2192 ${edge.right}`;
    if (closeBtn) closeBtn.addEventListener('click', () => closeInspector());

    labelInput.value = edge.label || '';
    colorPicker.value = isHexColor6(edge.color) ? edge.color.trim() : '#64748b';
    colorText.value = edge.color || '';

    const currentType = edge.edgeType || '>';
    let matchedType = false;
    for (const t of edgeTypes) {
        const opt = document.createElement('option');
        opt.value = t.val;
        opt.textContent = t.label;
        if (currentType === t.val) {
            opt.selected = true;
            matchedType = true;
        }
        typeSelect.appendChild(opt);
    }
    if (!matchedType) {
        const customOpt = document.createElement('option');
        customOpt.value = currentType;
        customOpt.textContent = currentType;
        customOpt.selected = true;
        typeSelect.appendChild(customOpt);
    }

    colorPicker.oninput = () => { colorText.value = colorPicker.value; };
    colorText.oninput = () => {
        if (isHexColor6(colorText.value)) {
            colorPicker.value = colorText.value.trim();
        }
    };

    saveBtn.onclick = () => {
        updateEdge(edge.left, edge.right, {
            label: labelInput.value.trim(),
            color: colorText.value.trim(),
            edgeType: typeSelect.value
        }, edgeTarget);
    };

    revBtn.onclick = () => {
        reverseEdge(edge.left, edge.right, edgeTarget);
    };

    delBtn.onclick = () => {
        if (confirm(`Delete edge from '${edge.left}' to '${edge.right}'?`)) {
            deleteEdge(edge.left, edge.right, edgeTarget);
        }
    };
}

// Interactive Inspector dialogs for Adding Node & Group (no browser prompt() popups)
export async function showAddNodeDialog() {
    clearHighlights();
    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    const ast = await getCurrentAst();
    const allNames = getAllNodeNames(ast);

    // Auto-suggest next unique node ID like node_1, node_2...
    let defaultId = 'node_1';
    let counter = 1;
    while (allNames.includes(defaultId)) {
        counter++;
        defaultId = `node_${counter}`;
    }

    const shapeOptions = ['box', 'roundedbox', 'circle', 'diamond', 'database', 'cloud', 'actor', 'condition', 'dots', 'document'];
    const shapeHtml = shapeOptions.map(s => `<option value="${s}">${s}</option>`).join('');

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge" style="background:#10b981;color:#fff;">+ NEW NODE</span>
            <span class="inspector-title">Add Node</span>
            <button type="button" class="inspector-close-btn" id="inspector-add-node-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Node ID (Name):</label>
                <input type="text" id="inspector-new-node-id" autocomplete="off" spellcheck="false" />
                <div class="inspector-validation-error" id="inspector-new-node-error"></div>
            </div>
            <div class="inspector-field">
                <label>Text Label (Optional):</label>
                <input type="text" id="inspector-new-node-label" placeholder="Display text (can have spaces)" />
            </div>
            <div class="inspector-field">
                <label>Shape:</label>
                <select id="inspector-new-node-shape">
                    <option value="">(default)</option>
                    ${shapeHtml}
                </select>
            </div>
            <div class="inspector-field">
                <label>Color:</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-new-node-color" value="#3b82f6" />
                    <input type="text" id="inspector-new-node-color-text" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-actions" style="margin-top: 12px;">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-create-node-btn">+ Create Node</button>
                <button type="button" class="inspector-btn" id="inspector-add-node-cancel-btn" style="background:#334155;">Cancel</button>
            </div>
        </div>
    `;

    const idInput = document.getElementById('inspector-new-node-id');
    const labelInput = document.getElementById('inspector-new-node-label');
    const shapeSelect = document.getElementById('inspector-new-node-shape');
    const colorPicker = document.getElementById('inspector-new-node-color');
    const colorText = document.getElementById('inspector-new-node-color-text');
    const createBtn = document.getElementById('inspector-create-node-btn');
    const errorEl = document.getElementById('inspector-new-node-error');
    const addNodeCloseBtn = document.getElementById('inspector-add-node-close-btn');
    const addNodeCancelBtn = document.getElementById('inspector-add-node-cancel-btn');

    idInput.value = defaultId;
    if (addNodeCloseBtn) addNodeCloseBtn.addEventListener('click', () => closeInspector());
    if (addNodeCancelBtn) addNodeCancelBtn.addEventListener('click', () => closeInspector());

    function checkValidity() {
        const val = idInput.value;
        const res = validateNodeId(val, null, allNames);
        if (!res.valid) {
            idInput.classList.add('is-invalid');
            if (errorEl) {
                errorEl.textContent = res.error;
                errorEl.classList.add('is-visible');
            }
            createBtn.disabled = true;
            return false;
        } else {
            idInput.classList.remove('is-invalid');
            if (errorEl) {
                errorEl.textContent = '';
                errorEl.classList.remove('is-visible');
            }
            createBtn.disabled = false;
            return true;
        }
    }

    idInput.oninput = checkValidity;
    idInput.onkeydown = (e) => {
        if (e.key === ' ') {
            e.preventDefault();
            if (errorEl) {
                errorEl.textContent = 'Spaces are not allowed in Node ID. (Use "Text Label" below for multi-word labels).';
                errorEl.classList.add('is-visible');
            }
            showToast('Spaces not allowed in Node ID (use Text Label for spaces)', true);
        } else if (e.key === 'Enter') {
            createBtn.click();
        }
    };

    colorPicker.oninput = () => { colorText.value = colorPicker.value; };
    colorText.oninput = () => {
        if (colorText.value.startsWith('#') && colorText.value.length === 7) {
            colorPicker.value = colorText.value;
        }
    };

    createBtn.onclick = async () => {
        if (!checkValidity()) {
            const res = validateNodeId(idInput.value, null, allNames);
            showToast(res.error, true);
            return;
        }
        const name = idInput.value.trim();
        const label = labelInput.value.trim() || undefined;
        const shape = shapeSelect.value || undefined;
        const color = colorText.value.trim() || undefined;

        await addNode(name, label, color, shape);
        closeInspector();
        showToast(`Created node '${name}'`);
    };

    setTimeout(() => { idInput.focus(); idInput.select(); }, 50);
}

export async function showAddGroupDialog() {
    clearHighlights();
    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    const ast = await getCurrentAst();
    const allNames = getAllNodeNames(ast);

    let defaultGroupId = 'group_1';
    let counter = 1;
    while (allNames.includes(defaultGroupId)) {
        counter++;
        defaultGroupId = `group_${counter}`;
    }

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge" style="background:#8b5cf6;color:#fff;">+ NEW GROUP</span>
            <span class="inspector-title">Add Group</span>
            <button type="button" class="inspector-close-btn" id="inspector-add-group-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Group ID (Name):</label>
                <input type="text" id="inspector-new-group-id" autocomplete="off" spellcheck="false" />
                <div class="inspector-validation-error" id="inspector-new-group-error"></div>
            </div>
            <div class="inspector-field">
                <label>Group Label (Optional):</label>
                <input type="text" id="inspector-new-group-label" placeholder="Display label (can have spaces)" />
            </div>
            <div class="inspector-field">
                <label>Initial Node ID inside Group:</label>
                <input type="text" id="inspector-new-group-node" />
            </div>
            <div class="inspector-field">
                <label>Group Color (Optional):</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-new-group-color" value="#8b5cf6" />
                    <input type="text" id="inspector-new-group-color-text" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-actions" style="margin-top: 12px;">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-create-group-btn" style="background:#8b5cf6;">+ Create Group</button>
                <button type="button" class="inspector-btn" id="inspector-add-group-cancel-btn" style="background:#334155;">Cancel</button>
            </div>
        </div>
    `;

    const idInput = document.getElementById('inspector-new-group-id');
    const labelInput = document.getElementById('inspector-new-group-label');
    const nodeInput = document.getElementById('inspector-new-group-node');
    const colorPicker = document.getElementById('inspector-new-group-color');
    const colorText = document.getElementById('inspector-new-group-color-text');
    const createBtn = document.getElementById('inspector-create-group-btn');
    const errorEl = document.getElementById('inspector-new-group-error');
    const addGroupCloseBtn = document.getElementById('inspector-add-group-close-btn');
    const addGroupCancelBtn = document.getElementById('inspector-add-group-cancel-btn');

    idInput.value = defaultGroupId;
    nodeInput.value = `${defaultGroupId}_node1`;
    if (addGroupCloseBtn) addGroupCloseBtn.addEventListener('click', () => closeInspector());
    if (addGroupCancelBtn) addGroupCancelBtn.addEventListener('click', () => closeInspector());

    function checkValidity() {
        const val = idInput.value;
        const res = validateNodeId(val, null, allNames);
        if (!res.valid) {
            idInput.classList.add('is-invalid');
            if (errorEl) {
                errorEl.textContent = res.error;
                errorEl.classList.add('is-visible');
            }
            createBtn.disabled = true;
            return false;
        } else {
            idInput.classList.remove('is-invalid');
            if (errorEl) {
                errorEl.textContent = '';
                errorEl.classList.remove('is-visible');
            }
            createBtn.disabled = false;
            return true;
        }
    }

    idInput.oninput = checkValidity;
    idInput.onkeydown = (e) => {
        if (e.key === ' ') {
            e.preventDefault();
            if (errorEl) {
                errorEl.textContent = 'Spaces are not allowed in Group ID. (Use "Group Label" for spaces).';
                errorEl.classList.add('is-visible');
            }
            showToast('Spaces not allowed in Group ID (use Group Label for spaces)', true);
        } else if (e.key === 'Enter') {
            createBtn.click();
        }
    };

    colorPicker.oninput = () => { colorText.value = colorPicker.value; };
    colorText.oninput = () => {
        if (colorText.value.startsWith('#') && colorText.value.length === 7) {
            colorPicker.value = colorText.value;
        }
    };

    createBtn.onclick = async () => {
        if (!checkValidity()) {
            const res = validateNodeId(idInput.value, null, allNames);
            showToast(res.error, true);
            return;
        }
        const groupId = idInput.value.trim();
        const groupLabel = labelInput.value.trim() || undefined;
        const initialNode = nodeInput.value.trim() || undefined;
        const color = colorText.value.trim() || undefined;

        await addGroupWithNode(groupId, groupLabel, color, initialNode);
        closeInspector();
        showToast(`Created group '${groupId}'`);
    };

    setTimeout(() => { idInput.focus(); idInput.select(); }, 50);
}

// Global dialog callers for Adding Node, Edge, Group
export function promptAddNode() {
    showAddNodeDialog();
}

export function promptAddEdge() {
    startConnectMode();
}

export function promptAddGroup() {
    showAddGroupDialog();
}

// Expose on window for inline event binding
if (typeof window !== 'undefined') {
    window.closeVisualInspector = closeInspector;
    window.promptAddNode = promptAddNode;
    window.promptAddEdge = promptAddEdge;
    window.promptAddGroup = promptAddGroup;
    window.showAddNodeDialog = showAddNodeDialog;
    window.showAddGroupDialog = showAddGroupDialog;
    window.startConnectMode = startConnectMode;
    window.cancelConnectMode = cancelConnectMode;
    window.visualCancelConnect = cancelConnectMode;
    window.visualDeleteEdge = deleteEdge;
    window.visualReverseEdge = reverseEdge;
}

