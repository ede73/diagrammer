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

// Find an edge by left and right endpoints inside the AST
export function findEdge(ast, left, right) {
    function scanContainer(container) {
        if (!container) return null;
        if (container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphEdge && obj.GraphEdge.left === left && obj.GraphEdge.right === right) {
                    return obj.GraphEdge;
                }
                const found = scanContainer(obj);
                if (found) return found;
            }
        }
        return null;
    }
    return scanContainer(ast);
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

export async function updateEdge(left, right, updates) {
    const ast = await getCurrentAst();
    const e = findEdge(ast, left, right);
    if (!e) return;

    if (updates.label !== undefined) e.label = updates.label || undefined;
    if (updates.color !== undefined) e.color = updates.color || undefined;
    if (updates.edgeType !== undefined) e.edgeType = updates.edgeType || '>';

    await commitAst(ast);
}

export async function deleteEdge(left, right) {
    const ast = await getCurrentAst();
    
    function filterContainer(container) {
        if (!container || !container._OBJECTS) return;
        const res = [];
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge && obj.GraphEdge.left === left && obj.GraphEdge.right === right) {
                continue; // delete matching edge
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

export async function reverseEdge(left, right) {
    const ast = await getCurrentAst();
    const e = findEdge(ast, left, right);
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
    function scan(container) {
        if (!container || !container._OBJECTS) return;
        for (const obj of container._OBJECTS) {
            if (obj.GraphEdge) {
                if (obj.GraphEdge.left === nodeName || obj.GraphEdge.right === nodeName) {
                    edges.push(obj.GraphEdge);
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
        const el = document.querySelector(`[data-node-name="${sourceNode}"], [id="node-${sourceNode}"]`);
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
    if (connectSourceNode) {
        banner.innerHTML = `
            <span class="connect-banner-icon">🔗</span>
            <span class="connect-banner-text">Source: <b>${connectSourceNode}</b> &rarr; Tap/click <b>Target node</b></span>
            <button type="button" class="connect-banner-cancel-btn" onclick="window.visualCancelConnect()">Cancel</button>
        `;
    } else {
        banner.innerHTML = `
            <span class="connect-banner-icon">🔗</span>
            <span class="connect-banner-text">Tap or click <b>Source node</b>...</span>
            <button type="button" class="connect-banner-cancel-btn" onclick="window.visualCancelConnect()">Cancel</button>
        `;
    }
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
            selectEdge(edgeInfo.left, edgeInfo.right, edgeEl);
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

function extractEdgeInfo(el) {
    const parentG = el.closest('[data-edge-left]') || el;
    if (parentG.dataset && parentG.dataset.edgeLeft && parentG.dataset.edgeRight) {
        return { left: parentG.dataset.edgeLeft, right: parentG.dataset.edgeRight };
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

async function selectEdge(left, right, element) {
    clearHighlights();
    selectedElement = { type: 'edge', id: `${left}->${right}`, element, left, right };
    if (element) {
        element.classList.add('visual-selected-edge');
    }

    const ast = await getCurrentAst();
    const e = findEdge(ast, left, right) || { left, right, edgeType: '>' };
    showEdgeInspector(e);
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
    const shapeHtml = shapeOptions.map(s => `<option value="${s}" ${vertex.shape === s ? 'selected' : ''}>${s}</option>`).join('');

    const targetOptions = otherNodes.map(n => `<option value="${n}">${n}</option>`).join('');

    const edgesHtml = connectedEdges.length === 0
        ? '<div class="inspector-empty-edges">No edges connected yet</div>'
        : connectedEdges.map(e => `
            <div class="inspector-edge-item">
                <span>${e.left === vertex.name ? `&rarr; to <b>${e.right}</b>` : `&larr; from <b>${e.left}</b>`} <small>(${e.edgeType || '>'}${e.label ? `: ${e.label}` : ''})</small></span>
                <button type="button" class="inspector-edge-del-btn" onclick="window.visualDeleteEdge('${e.left}', '${e.right}')" title="Delete edge">&times;</button>
            </div>
        `).join('');

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge">Node</span>
            <span class="inspector-title">${vertex.name}</span>
            <button type="button" class="inspector-close-btn" onclick="window.closeVisualInspector()">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Node ID (Name):</label>
                <div style="display: flex; gap: 6px;">
                    <input type="text" id="inspector-node-name" value="${vertex.name}" autocomplete="off" spellcheck="false" />
                    <button type="button" class="inspector-btn inspector-btn-rename" id="inspector-node-rename-btn">Rename</button>
                </div>
                <div class="inspector-validation-error" id="inspector-name-error"></div>
            </div>
            <div class="inspector-field">
                <label>Text Label:</label>
                <input type="text" id="inspector-node-label" value="${vertex.label !== undefined ? vertex.label : ''}" placeholder="${vertex.name}" />
            </div>
            <div class="inspector-field">
                <label>Color:</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-node-color" value="${vertex.color && vertex.color.startsWith('#') ? vertex.color : '#3b82f6'}" />
                    <input type="text" id="inspector-node-color-text" value="${vertex.color || ''}" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-field">
                <label>Shape:</label>
                <select id="inspector-node-shape">
                    <option value="">(default)</option>
                    ${shapeHtml}
                </select>
            </div>
            <div class="inspector-actions">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-node-save-btn">Save Changes</button>
                <button type="button" class="inspector-btn inspector-btn-danger" id="inspector-node-del-btn">Delete Node</button>
            </div>
            <div class="inspector-field" style="margin-top: 4px;">
                <label>Connected Edges (${connectedEdges.length}):</label>
                <div class="inspector-edge-list">
                    ${edgesHtml}
                </div>
            </div>
            <div style="margin-top: 4px;">
                <button type="button" class="inspector-connect-mode-btn" id="inspector-start-connect-btn">🔗 Tap/Click Target on Graph to Connect &rarr;</button>
            </div>
            ${otherNodes.length > 0 ? `
            <div class="inspector-connect-row">
                <label>Quick Link:</label>
                <select id="inspector-connect-target">${targetOptions}</select>
                <select id="inspector-connect-type">
                    <option value=">">&gt; (directed)</option>
                    <option value="->">-&gt; (dashed)</option>
                    <option value=".>">.&gt; (dotted)</option>
                    <option value="<>">&lt;&gt; (dual)</option>
                </select>
                <button type="button" class="inspector-btn inspector-btn-connect" id="inspector-connect-btn">+ Link</button>
            </div>
            ` : ''}
        </div>
    `;

    // Bind event handlers
    const nameInput = document.getElementById('inspector-node-name');
    const renameBtn = document.getElementById('inspector-node-rename-btn');
    const nameErrorEl = document.getElementById('inspector-name-error');
    const labelInput = document.getElementById('inspector-node-label');
    const colorPicker = document.getElementById('inspector-node-color');
    const colorText = document.getElementById('inspector-node-color-text');
    const shapeSelect = document.getElementById('inspector-node-shape');
    const saveBtn = document.getElementById('inspector-node-save-btn');
    const delBtn = document.getElementById('inspector-node-del-btn');
    const connectBtn = document.getElementById('inspector-connect-btn');
    const startConnectBtn = document.getElementById('inspector-start-connect-btn');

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

function showEdgeInspector(edge) {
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
    const typeHtml = edgeTypes.map(t => `<option value="${t.val}" ${edge.edgeType === t.val ? 'selected' : ''}>${t.label}</option>`).join('');

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge">Edge</span>
            <span class="inspector-title">${edge.left} &rarr; ${edge.right}</span>
            <button type="button" class="inspector-close-btn" onclick="window.closeVisualInspector()">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Edge Label / Message:</label>
                <input type="text" id="inspector-edge-label" value="${edge.label || ''}" placeholder="Edge label..." />
            </div>
            <div class="inspector-field">
                <label>Color:</label>
                <div class="color-picker-row">
                    <input type="color" id="inspector-edge-color" value="${edge.color && edge.color.startsWith('#') ? edge.color : '#64748b'}" />
                    <input type="text" id="inspector-edge-color-text" value="${edge.color || ''}" placeholder="#hex or $(var)" />
                </div>
            </div>
            <div class="inspector-field">
                <label>Arrowhead Type:</label>
                <select id="inspector-edge-type">
                    ${typeHtml}
                </select>
            </div>
            <div class="inspector-actions">
                <button type="button" class="inspector-btn inspector-btn-save" id="inspector-edge-save-btn">Save</button>
                <button type="button" class="inspector-btn inspector-btn-reverse" id="inspector-edge-rev-btn">&harr; Reverse</button>
                <button type="button" class="inspector-btn inspector-btn-danger" id="inspector-edge-del-btn">Delete</button>
            </div>
        </div>
    `;

    const labelInput = document.getElementById('inspector-edge-label');
    const colorPicker = document.getElementById('inspector-edge-color');
    const colorText = document.getElementById('inspector-edge-color-text');
    const typeSelect = document.getElementById('inspector-edge-type');
    const saveBtn = document.getElementById('inspector-edge-save-btn');
    const revBtn = document.getElementById('inspector-edge-rev-btn');
    const delBtn = document.getElementById('inspector-edge-del-btn');

    colorPicker.oninput = () => { colorText.value = colorPicker.value; };
    colorText.oninput = () => {
        if (colorText.value.startsWith('#') && colorText.value.length === 7) {
            colorPicker.value = colorText.value;
        }
    };

    saveBtn.onclick = () => {
        updateEdge(edge.left, edge.right, {
            label: labelInput.value.trim(),
            color: colorText.value.trim(),
            edgeType: typeSelect.value
        });
    };

    revBtn.onclick = () => {
        reverseEdge(edge.left, edge.right);
    };

    delBtn.onclick = () => {
        if (confirm(`Delete edge from '${edge.left}' to '${edge.right}'?`)) {
            deleteEdge(edge.left, edge.right);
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
            <button type="button" class="inspector-close-btn" onclick="window.closeVisualInspector()">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Node ID (Name):</label>
                <input type="text" id="inspector-new-node-id" value="${defaultId}" autocomplete="off" spellcheck="false" />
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
                <button type="button" class="inspector-btn" onclick="window.closeVisualInspector()" style="background:#334155;">Cancel</button>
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
            <button type="button" class="inspector-close-btn" onclick="window.closeVisualInspector()">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-field">
                <label>Group ID (Name):</label>
                <input type="text" id="inspector-new-group-id" value="${defaultGroupId}" autocomplete="off" spellcheck="false" />
                <div class="inspector-validation-error" id="inspector-new-group-error"></div>
            </div>
            <div class="inspector-field">
                <label>Group Label (Optional):</label>
                <input type="text" id="inspector-new-group-label" placeholder="Display label (can have spaces)" />
            </div>
            <div class="inspector-field">
                <label>Initial Node ID inside Group:</label>
                <input type="text" id="inspector-new-group-node" value="${defaultGroupId}_node1" />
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
                <button type="button" class="inspector-btn" onclick="window.closeVisualInspector()" style="background:#334155;">Cancel</button>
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

