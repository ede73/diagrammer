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

        // 1. Rename edges & layout constraint targets if renaming
        if (isRenaming && container._OBJECTS) {
            for (const obj of container._OBJECTS) {
                if (obj.GraphEdge) {
                    if (obj.GraphEdge.left === cleanOld) obj.GraphEdge.left = cleanNew;
                    if (obj.GraphEdge.right === cleanOld) obj.GraphEdge.right = cleanNew;
                }
            }
        }
        if (isRenaming && container.layout && Array.isArray(container.layout.constraints)) {
            renameTargetInConstraints(container.layout.constraints, cleanOld, cleanNew);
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
        if (container.layout && Array.isArray(container.layout.constraints)) {
            purgeTargetFromConstraints(container, name);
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
// Group-Aware Layout Hints AST Helpers & Mutations
// =============================================================================

function isRealGroup(obj) {
    return Boolean(obj && obj.__PSEUDOTYPE === 'GraphGroup' && !obj.isInnerGraph && obj.name);
}

function getVertexNameFromObj(obj) {
    if (!obj) return null;
    if (obj.GraphVertex && obj.GraphVertex.name) return obj.GraphVertex.name;
    if (obj.__PSEUDOTYPE === 'GraphVertex' && obj.name) return obj.name;
    return null;
}

function collectGroupOwnedVertexNames(container, outSet) {
    if (!container || !Array.isArray(container._OBJECTS)) return;
    for (const obj of container._OBJECTS) {
        if (!obj) continue;
        if (obj.__PSEUDOTYPE === 'GraphGroup') {
            if (obj.isInnerGraph) {
                collectGroupOwnedVertexNames(obj, outSet);
            } else {
                collectOwnedVerticesInsideGroup(obj, outSet);
            }
        }
    }
}

function collectOwnedVerticesInsideGroup(groupObj, outSet) {
    if (!groupObj || !Array.isArray(groupObj._OBJECTS)) return;
    for (const obj of groupObj._OBJECTS) {
        if (!obj) continue;
        const vName = getVertexNameFromObj(obj);
        if (vName) {
            outSet.add(vName);
        } else if (obj.__PSEUDOTYPE === 'GraphGroup') {
            collectOwnedVerticesInsideGroup(obj, outSet);
        }
    }
}

export function getContainerDirectMembers(container) {
    const nodes = [];
    const groups = [];
    const seenNodes = new Set();
    const seenGroups = new Set();
    const isRootCanvas = Boolean(container && container.__PSEUDOTYPE !== 'GraphGroup');

    // Compute vertices owned by descendant real groups so they never leak into an ancestor scope
    const descendantGroupNodes = new Set();
    collectGroupOwnedVertexNames(container, descendantGroupNodes);

    function addNodeName(n) {
        if (n && !seenNodes.has(n) && !descendantGroupNodes.has(n)) {
            seenNodes.add(n);
            nodes.push(n);
        }
    }

    function scanInnerObjects(objs) {
        if (!Array.isArray(objs)) return;
        for (const obj of objs) {
            if (!obj) continue;
            const vName = getVertexNameFromObj(obj);
            if (vName) {
                addNodeName(vName);
            } else if (obj.__PSEUDOTYPE === 'GraphGroup') {
                if (obj.isInnerGraph) {
                    scanInnerObjects(obj._OBJECTS);
                } else if (obj.name && !seenGroups.has(obj.name)) {
                    seenGroups.add(obj.name);
                    groups.push(obj.name);
                }
            }
        }
    }

    if (container) {
        scanInnerObjects(container._OBJECTS);
        // On Root canvas, _ROOTVERTICES holds implicitly created edge vertices too;
        // filtering out descendantGroupNodes keeps only true root-level vertices.
        if (isRootCanvas && Array.isArray(container._ROOTVERTICES)) {
            for (const rv of container._ROOTVERTICES) {
                addNodeName(getVertexNameFromObj(rv));
            }
        }
    }

    return {
        nodes,
        groups,
        all: [...nodes, ...groups]
    };
}

export function findAllGroups(ast) {
    const result = [];
    function scan(container, parentScopeType, parentGroupName) {
        if (!container || !Array.isArray(container._OBJECTS)) return;
        for (const obj of container._OBJECTS) {
            if (isRealGroup(obj)) {
                result.push({
                    group: obj,
                    name: obj.name,
                    label: obj.label || obj.name,
                    parentContainer: container,
                    parentScopeType,
                    parentGroupName
                });
                scan(obj, 'group', obj.name);
            }
        }
    }
    scan(ast, 'root', null);
    return result;
}

export function findGroupEntry(ast, groupName) {
    return findAllGroups(ast).find(g => g.name === groupName) || null;
}

export function findOwningScopeForTarget(ast, targetId, targetKindHint = null) {
    if (targetKindHint === 'group') {
        const entry = findGroupEntry(ast, targetId);
        if (entry) {
            const members = getContainerDirectMembers(entry.parentContainer);
            return {
                container: entry.parentContainer,
                scopeType: entry.parentScopeType,
                scopeGroupName: entry.parentGroupName,
                scopeLabel: entry.parentScopeType === 'root' ? 'Root' : `Group: ${entry.parentGroupName}`,
                targetKind: 'group',
                directMembers: members.all,
                siblings: members.all.filter(m => m !== targetId)
            };
        }
    }

    // Check Root direct members first, then recurse into real child groups
    function searchContainer(container, scopeType, scopeGroupName) {
        const members = getContainerDirectMembers(container);
        if (members.nodes.includes(targetId) || members.groups.includes(targetId)) {
            return {
                container,
                scopeType,
                scopeGroupName,
                scopeLabel: scopeType === 'root' ? 'Root' : `Group: ${scopeGroupName}`,
                targetKind: members.groups.includes(targetId) ? 'group' : 'node',
                directMembers: members.all,
                siblings: members.all.filter(m => m !== targetId)
            };
        }
        if (Array.isArray(container._OBJECTS)) {
            for (const obj of container._OBJECTS) {
                if (isRealGroup(obj)) {
                    const found = searchContainer(obj, 'group', obj.name);
                    if (found) return found;
                }
            }
        }
        return null;
    }

    const found = searchContainer(ast, 'root', null);
    if (found) return found;

    // Fallback to root if vertex is only referenced via edges
    const rootMembers = getContainerDirectMembers(ast);
    return {
        container: ast,
        scopeType: 'root',
        scopeGroupName: null,
        scopeLabel: 'Root',
        targetKind: 'node',
        directMembers: rootMembers.all,
        siblings: rootMembers.all.filter(m => m !== targetId)
    };
}

function resolveScopeContainer(ast, scopeType, scopeGroupName) {
    if (scopeType === 'root' || !scopeGroupName) return ast;
    const entry = findGroupEntry(ast, scopeGroupName);
    return entry ? entry.group : null;
}

function ensureLayoutConfig(container) {
    if (!container.layout || typeof container.layout !== 'object') {
        container.layout = {};
    }
    if (!Array.isArray(container.layout.constraints)) {
        container.layout.constraints = [];
    }
    return container.layout;
}

function pruneEmptyLayout(container) {
    if (!container || !container.layout) return;
    const l = container.layout;
    const hasScalar = Boolean(
        l.engine || l.direction || l.padding || l.nodesep || l.ranksep || l.edgesize || l.margin
    );
    const hasProps = l.properties && Object.keys(l.properties).length > 0;
    const hasConstraints = Array.isArray(l.constraints) && l.constraints.length > 0;
    if (!hasScalar && !hasProps && !hasConstraints) {
        delete container.layout;
    }
}

function renameTargetInConstraints(constraints, oldName, newName) {
    for (const c of constraints) {
        if (Array.isArray(c.targets)) {
            c.targets = c.targets.map(t => (t === oldName ? newName : t));
        }
        if (Array.isArray(c.lhs)) {
            c.lhs = c.lhs.map(t => (t === oldName ? newName : t));
        }
        if (Array.isArray(c.rhs)) {
            c.rhs = c.rhs.map(t => (t === oldName ? newName : t));
        }
    }
}

function purgeTargetFromConstraints(container, name) {
    if (!container.layout || !Array.isArray(container.layout.constraints)) return;
    const cleaned = [];
    for (const c of container.layout.constraints) {
        if (c.kind === 'order') {
            const lhs = (c.lhs || []).filter(t => t !== name);
            const rhs = (c.rhs || []).filter(t => t !== name);
            if (lhs.length > 0 && rhs.length > 0) {
                cleaned.push({ ...c, lhs, rhs });
            }
        } else if (Array.isArray(c.targets)) {
            const targets = c.targets.filter(t => t !== name);
            const minLen = (c.kind === 'align' || c.kind === 'adjacent' || c.kind === 'together') ? 2 : 1;
            if (targets.length >= minLen) {
                cleaned.push({ ...c, targets });
            }
        }
    }
    container.layout.constraints = cleaned;
    pruneEmptyLayout(container);
}

export function formatLayoutConstraint(c) {
    if (!c || !c.kind) return '';
    switch (c.kind) {
        case 'order':
            return `${(c.lhs || []).join(', ')} ${c.relation || 'before'} ${(c.rhs || []).join(', ')}`;
        case 'first':
            return `first ${(c.targets || []).join(', ')}`;
        case 'last':
            return `last ${(c.targets || []).join(', ')}`;
        case 'align':
            return `align ${(c.targets || []).join(', ')}`;
        case 'adjacent':
            return `adjacent ${(c.targets || []).join(', ')}`;
        case 'together':
            return `together ${(c.targets || []).join(', ')}`;
        case 'wall':
            return `${c.wall || 'north'} ${(c.targets || []).join(', ')}`;
        default:
            return c.kind;
    }
}

function constraintMentionsTarget(c, targetId) {
    if (!c) return false;
    if (Array.isArray(c.targets) && c.targets.includes(targetId)) return true;
    if (Array.isArray(c.lhs) && c.lhs.includes(targetId)) return true;
    if (Array.isArray(c.rhs) && c.rhs.includes(targetId)) return true;
    return false;
}

function isUnaryPinMatch(c, pinKey) {
    if (!c) return false;
    if (pinKey === 'first' || pinKey === 'last') return c.kind === pinKey;
    return c.kind === 'wall' && c.wall === pinKey;
}

function hasUnaryPin(container, targetId, pinKey) {
    const list = (container && container.layout && Array.isArray(container.layout.constraints))
        ? container.layout.constraints
        : [];
    return list.some(c => isUnaryPinMatch(c, pinKey) && Array.isArray(c.targets) && c.targets.includes(targetId));
}

function removeUnaryPinFromList(constraints, targetId, pinKey) {
    const out = [];
    for (const c of constraints) {
        if (isUnaryPinMatch(c, pinKey) && Array.isArray(c.targets) && c.targets.includes(targetId)) {
            const rem = c.targets.filter(t => t !== targetId);
            if (rem.length > 0) {
                out.push({ ...c, targets: rem });
            }
        } else {
            out.push(c);
        }
    }
    return out;
}

const OPPOSITE_PIN = {
    first: 'last',
    last: 'first',
    north: 'south',
    south: 'north',
    east: 'west',
    west: 'east'
};

export async function toggleLayoutPin(scopeType, scopeGroupName, targetId, pinKey) {
    const ast = await getCurrentAst();
    const container = resolveScopeContainer(ast, scopeType, scopeGroupName);
    if (!container) return false;

    const layout = ensureLayoutConfig(container);
    const alreadyActive = hasUnaryPin(container, targetId, pinKey);

    if (alreadyActive) {
        layout.constraints = removeUnaryPinFromList(layout.constraints, targetId, pinKey);
    } else {
        const opp = OPPOSITE_PIN[pinKey];
        if (opp) {
            layout.constraints = removeUnaryPinFromList(layout.constraints, targetId, opp);
        }
        if (pinKey === 'first' || pinKey === 'last') {
            layout.constraints.push({ kind: pinKey, targets: [targetId] });
        } else {
            layout.constraints.push({ kind: 'wall', wall: pinKey, targets: [targetId] });
        }
    }

    pruneEmptyLayout(container);
    await commitAst(ast);
    return true;
}

export async function addLayoutConstraint(scopeType, scopeGroupName, relation, primaryTarget, secondaryTarget = null) {
    if (!primaryTarget) return false;
    const ast = await getCurrentAst();
    const container = resolveScopeContainer(ast, scopeType, scopeGroupName);
    if (!container) return false;

    const layout = ensureLayoutConfig(container);
    let newConstraint = null;

    if (relation === 'before' || relation === 'after') {
        if (!secondaryTarget || secondaryTarget === primaryTarget) {
            showToast('Pick two distinct targets in the same scope', true);
            return false;
        }
        newConstraint = { kind: 'order', lhs: [primaryTarget], relation, rhs: [secondaryTarget] };
    } else if (relation === 'align' || relation === 'adjacent' || relation === 'together') {
        if (!secondaryTarget || secondaryTarget === primaryTarget) {
            showToast('Pick two distinct targets in the same scope', true);
            return false;
        }
        newConstraint = { kind: relation, targets: [primaryTarget, secondaryTarget] };
    } else if (relation === 'first' || relation === 'last') {
        const opp = OPPOSITE_PIN[relation];
        if (opp) layout.constraints = removeUnaryPinFromList(layout.constraints, primaryTarget, opp);
        newConstraint = { kind: relation, targets: [primaryTarget] };
    } else if (relation === 'north' || relation === 'south' || relation === 'east' || relation === 'west') {
        const opp = OPPOSITE_PIN[relation];
        if (opp) layout.constraints = removeUnaryPinFromList(layout.constraints, primaryTarget, opp);
        newConstraint = { kind: 'wall', wall: relation, targets: [primaryTarget] };
    } else {
        return false;
    }

    const newSig = JSON.stringify(newConstraint);
    if (!layout.constraints.some(c => JSON.stringify(c) === newSig)) {
        layout.constraints.push(newConstraint);
    }

    await commitAst(ast);
    return true;
}

export async function removeLayoutConstraint(scopeType, scopeGroupName, constraintIndex) {
    const ast = await getCurrentAst();
    const container = resolveScopeContainer(ast, scopeType, scopeGroupName);
    if (!container || !container.layout || !Array.isArray(container.layout.constraints)) return false;

    if (constraintIndex >= 0 && constraintIndex < container.layout.constraints.length) {
        container.layout.constraints.splice(constraintIndex, 1);
    }
    pruneEmptyLayout(container);
    await commitAst(ast);
    return true;
}

export async function updateContainerLayoutSettings(scopeType, scopeGroupName, settings = {}) {
    const ast = await getCurrentAst();
    const container = resolveScopeContainer(ast, scopeType, scopeGroupName);
    if (!container) return false;

    const layout = ensureLayoutConfig(container);

    if (settings.direction !== undefined) {
        const dirVal = String(settings.direction || '').trim();
        if (dirVal) {
            layout.direction = dirVal;
            if (scopeType === 'root') ast.direction = dirVal;
        } else {
            delete layout.direction;
            if (scopeType === 'root') delete ast.direction;
        }
    }
    if (settings.ranksep !== undefined) {
        const val = String(settings.ranksep || '').trim();
        if (val) {
            const num = Number(val);
            if (!Number.isFinite(num) || num < 0) {
                showToast('rank-separation must be a non-negative number', true);
                return false;
            }
            layout.ranksep = val;
        } else {
            delete layout.ranksep;
        }
    }
    if (settings.nodesep !== undefined) {
        const val = String(settings.nodesep || '').trim();
        if (val) {
            const num = Number(val);
            if (!Number.isFinite(num) || num < 0) {
                showToast('node-separation must be a non-negative number', true);
                return false;
            }
            layout.nodesep = val;
        } else {
            delete layout.nodesep;
        }
    }

    pruneEmptyLayout(container);
    await commitAst(ast);
    return true;
}

// =============================================================================
// Drag-to-Layout Heuristic Engine (Group-Aware Direct Manipulation)
// =============================================================================
const NODE_SVG_SELECTOR = '.dl-node, .ds-node, .dt-node, .grid-node, [data-node-name], g.node, [id^="node-"]';

let dragSession = null;
let dragListenersBound = false;

function isLandscapeDirectionStr(dir) {
    const d = String(dir || '').trim().toLowerCase();
    return d === 'lr' || d === 'left-right' || d === 'landscape' || d === 'horizontal';
}

function findSvgElementForTarget(targetId) {
    const graphContainer = document.getElementById('diagrammer-graph');
    if (!graphContainer || !targetId) return null;
    const escaped = (typeof CSS !== 'undefined' && CSS.escape)
        ? CSS.escape(targetId)
        : targetId.replace(/["\\]/g, '\\$&');
    return (
        graphContainer.querySelector(`[data-node-name="${escaped}"]`) ||
        graphContainer.querySelector(`#node-${escaped}`) ||
        graphContainer.querySelector(`[data-group-name="${escaped}"]`) ||
        graphContainer.querySelector(`#group-${escaped}`) ||
        null
    );
}

/**
 * Pure geometric heuristic that infers a declarative layout hint when dragging
 * `nodeName` to `(dropX, dropY)` relative to direct siblings in its owning scope.
 */
export function inferDragLayoutHint(dropX, dropY, ctx) {
    if (!ctx || !ctx.nodeName) return null;
    const { nodeName, isLR, siblings, scopeBounds } = ctx;

    // 1. Find closest direct sibling in the same container
    let closest = null;
    let bestDist = Infinity;
    for (const s of siblings || []) {
        const dx = dropX - s.cx;
        const dy = dropY - s.cy;
        const dist = Math.hypot(dx, dy);
        if (dist < bestDist) {
            bestDist = dist;
            closest = s;
        }
    }

    // 2. Same-rank lateral neighbor -> `adjacent` (exact left/right or top/bottom order)
    if (closest) {
        const dx = dropX - closest.cx;
        const dy = dropY - closest.cy;
        if (!isLR) {
            const sameRowBand = Math.abs(dy) <= Math.max(closest.height * 0.9, 38);
            const closeLaterally = Math.abs(dx) <= Math.max(closest.width * 2.4, 240);
            if (sameRowBand && closeLaterally) {
                const targets = dx >= 0 ? [closest.id, nodeName] : [nodeName, closest.id];
                return {
                    kind: 'adjacent',
                    targets,
                    targetSibling: closest.id,
                    dsl: `adjacent ${targets.join(', ')}`
                };
            }
        } else {
            const sameColBand = Math.abs(dx) <= Math.max(closest.width * 0.9, 48);
            const closeVertically = Math.abs(dy) <= Math.max(closest.height * 2.4, 180);
            if (sameColBand && closeVertically) {
                const targets = dy >= 0 ? [closest.id, nodeName] : [nodeName, closest.id];
                return {
                    kind: 'adjacent',
                    targets,
                    targetSibling: closest.id,
                    dsl: `adjacent ${targets.join(', ')}`
                };
            }
        }
    }

    // 3. Outer wall pin when dragged clearly past the owning container's bounds
    if (scopeBounds) {
        const pad = 18;
        const overTop = scopeBounds.top - dropY;
        const overBottom = dropY - scopeBounds.bottom;
        const overLeft = scopeBounds.left - dropX;
        const overRight = dropX - scopeBounds.right;
        const maxOver = Math.max(overTop, overBottom, overLeft, overRight);
        if (maxOver >= pad) {
            let wall = 'north';
            if (maxOver === overBottom) wall = 'south';
            else if (maxOver === overLeft) wall = 'west';
            else if (maxOver === overRight) wall = 'east';
            return {
                kind: 'wall',
                wall,
                targets: [nodeName],
                targetSibling: null,
                dsl: `${wall} ${nodeName}`
            };
        }
    }

    // 4. Relative flow-axis ordering against closest direct sibling (`before` / `after`)
    if (closest) {
        const dx = dropX - closest.cx;
        const dy = dropY - closest.cy;
        const isBefore = !isLR ? dy < 0 : dx < 0;
        const relation = isBefore ? 'before' : 'after';
        return {
            kind: 'order',
            lhs: [nodeName],
            relation,
            rhs: [closest.id],
            targetSibling: closest.id,
            dsl: `${nodeName} ${relation} ${closest.id}`
        };
    }

    return null;
}

function removeConflictingConstraintsForDrag(constraints, nodeName, hint) {
    const peerId = hint.targetSibling;
    const out = [];
    for (const c of constraints) {
        if (!c || !c.kind) continue;

        // If dropping onto a compass wall, clear prior walls & extreme pins for nodeName
        if (hint.kind === 'wall') {
            if ((c.kind === 'wall' || c.kind === 'first' || c.kind === 'last') && Array.isArray(c.targets) && c.targets.includes(nodeName)) {
                const rem = c.targets.filter(t => t !== nodeName);
                if (rem.length > 0) out.push({ ...c, targets: rem });
                continue;
            }
            out.push(c);
            continue;
        }

        // If snapping relative to a sibling (adjacent or before/after), clear direct pair conflicts
        if (peerId) {
            if (c.kind === 'order') {
                const mentionsNode = (c.lhs || []).includes(nodeName) || (c.rhs || []).includes(nodeName);
                const mentionsPeer = (c.lhs || []).includes(peerId) || (c.rhs || []).includes(peerId);
                if (mentionsNode && mentionsPeer) continue;
            }
            if ((c.kind === 'adjacent' || c.kind === 'align' || c.kind === 'together') && Array.isArray(c.targets)) {
                if (c.targets.includes(nodeName) && c.targets.includes(peerId)) {
                    const rem = c.targets.filter(t => t !== nodeName);
                    if (rem.length >= 2) out.push({ ...c, targets: rem });
                    continue;
                }
            }
            // Also clear conflicting extreme pins on the dragged node so the drop takes effect visibly
            if ((c.kind === 'first' || c.kind === 'last' || c.kind === 'wall') && Array.isArray(c.targets) && c.targets.includes(nodeName)) {
                const rem = c.targets.filter(t => t !== nodeName);
                if (rem.length > 0) out.push({ ...c, targets: rem });
                continue;
            }
        }

        out.push(c);
    }
    return out;
}

async function applySynthesizedDragHint(scopeType, scopeGroupName, nodeName, hint) {
    if (!hint) return false;
    const ast = await getCurrentAst();
    const container = resolveScopeContainer(ast, scopeType, scopeGroupName);
    if (!container) return false;

    const layout = ensureLayoutConfig(container);
    layout.constraints = removeConflictingConstraintsForDrag(layout.constraints, nodeName, hint);

    let newConstraint = null;
    if (hint.kind === 'adjacent') {
        newConstraint = { kind: 'adjacent', targets: [...hint.targets] };
    } else if (hint.kind === 'wall') {
        newConstraint = { kind: 'wall', wall: hint.wall, targets: [nodeName] };
    } else if (hint.kind === 'order') {
        newConstraint = { kind: 'order', lhs: [...hint.lhs], relation: hint.relation, rhs: [...hint.rhs] };
    }
    if (!newConstraint) return false;

    const sig = JSON.stringify(newConstraint);
    if (!layout.constraints.some(c => JSON.stringify(c) === sig)) {
        layout.constraints.push(newConstraint);
    }

    await commitAst(ast);
    showToast(`Layout hint: ${hint.dsl}`);
    return true;
}

function ensureDragOverlayElements() {
    let ghost = document.getElementById('visual-drag-ghost');
    if (!ghost) {
        ghost = document.createElement('div');
        ghost.id = 'visual-drag-ghost';
        ghost.className = 'visual-drag-ghost';
        document.body.appendChild(ghost);
    }
    let pill = document.getElementById('visual-drag-hint-pill');
    if (!pill) {
        pill = document.createElement('div');
        pill.id = 'visual-drag-hint-pill';
        pill.className = 'visual-drag-hint-pill';
        document.body.appendChild(pill);
    }
    return { ghost, pill };
}

function cleanupDragVisuals() {
    if (dragSession && dragSession.nodeEl) {
        dragSession.nodeEl.classList.remove('visual-dragging-source');
    }
    document.querySelectorAll('.visual-drag-target-sibling').forEach(el => {
        el.classList.remove('visual-drag-target-sibling');
    });
    const ghost = document.getElementById('visual-drag-ghost');
    if (ghost) ghost.remove();
    const pill = document.getElementById('visual-drag-hint-pill');
    if (pill) pill.remove();
}

function cancelNodeDrag() {
    if (!dragSession) return;
    cleanupDragVisuals();
    dragSession = null;
    window.__isNodeDragging = false;
}

function handleNodeMouseDown(e) {
    if (!isVisualEditingActive || isConnectMode || e.button !== 0) return;
    const nodeEl = e.target.closest(NODE_SVG_SELECTOR);
    if (!nodeEl) return;
    const nodeName = extractNodeName(nodeEl);
    if (!nodeName) return;

    const rect = nodeEl.getBoundingClientRect();
    dragSession = {
        nodeName,
        nodeEl,
        startX: e.clientX,
        startY: e.clientY,
        width: Math.max(rect.width, 64),
        height: Math.max(rect.height, 32),
        active: false,
        ctxPromise: null,
        ctx: null,
        lastHint: null
    };
}

async function buildDragContext(nodeName, nodeEl) {
    const ast = await getCurrentAst();
    const scope = findOwningScopeForTarget(ast, nodeName, 'node');
    const dir = (scope.container && scope.container.layout && scope.container.layout.direction)
        || (scope.scopeType === 'root' ? ast.direction : '')
        || '';
    const isLR = isLandscapeDirectionStr(dir);

    const siblings = [];
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;

    const selfRect = nodeEl.getBoundingClientRect();
    if (selfRect.width > 0 && selfRect.height > 0) {
        minX = Math.min(minX, selfRect.left);
        minY = Math.min(minY, selfRect.top);
        maxX = Math.max(maxX, selfRect.right);
        maxY = Math.max(maxY, selfRect.bottom);
    }

    for (const sibId of scope.siblings) {
        const el = findSvgElementForTarget(sibId);
        if (!el) continue;
        const r = el.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0) continue;
        siblings.push({
            id: sibId,
            el,
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
            width: r.width,
            height: r.height,
            cx: r.left + r.width / 2,
            cy: r.top + r.height / 2
        });
        minX = Math.min(minX, r.left);
        minY = Math.min(minY, r.top);
        maxX = Math.max(maxX, r.right);
        maxY = Math.max(maxY, r.bottom);
    }

    let scopeBounds = null;
    if (scope.scopeType === 'group' && scope.scopeGroupName) {
        const grpEl = findSvgElementForTarget(scope.scopeGroupName);
        if (grpEl) {
            const gr = grpEl.getBoundingClientRect();
            if (gr.width > 0 && gr.height > 0) {
                scopeBounds = { left: gr.left, top: gr.top, right: gr.right, bottom: gr.bottom };
            }
        }
    }
    if (!scopeBounds && Number.isFinite(minX)) {
        scopeBounds = { left: minX, top: minY, right: maxX, bottom: maxY };
    }

    return {
        nodeName,
        scopeType: scope.scopeType,
        scopeGroupName: scope.scopeGroupName,
        scopeLabel: scope.scopeLabel,
        isLR,
        siblings,
        scopeBounds
    };
}

function handleDragMouseMove(e) {
    if (!dragSession) return;
    const dist = Math.hypot(e.clientX - dragSession.startX, e.clientY - dragSession.startY);
    if (!dragSession.active) {
        if (dist < 9) return;
        dragSession.active = true;
        window.__isNodeDragging = true;
        dragSession.nodeEl.classList.add('visual-dragging-source');
        const currentSession = dragSession;
        currentSession.ctxPromise = buildDragContext(currentSession.nodeName, currentSession.nodeEl).then(ctx => {
            if (dragSession === currentSession) {
                currentSession.ctx = ctx;
            }
            return ctx;
        });
    }

    e.preventDefault();
    const { ghost, pill } = ensureDragOverlayElements();
    ghost.style.width = `${Math.round(dragSession.width)}px`;
    ghost.style.height = `${Math.round(dragSession.height)}px`;
    ghost.style.left = `${e.clientX}px`;
    ghost.style.top = `${e.clientY}px`;
    ghost.textContent = dragSession.nodeName;

    pill.style.left = `${e.clientX}px`;
    pill.style.top = `${e.clientY - dragSession.height / 2}px`;

    if (dragSession.ctx) {
        const hint = inferDragLayoutHint(e.clientX, e.clientY, dragSession.ctx);
        dragSession.lastHint = hint;

        document.querySelectorAll('.visual-drag-target-sibling').forEach(el => {
            el.classList.remove('visual-drag-target-sibling');
        });
        if (hint && hint.targetSibling) {
            const match = dragSession.ctx.siblings.find(s => s.id === hint.targetSibling);
            if (match && match.el) match.el.classList.add('visual-drag-target-sibling');
        }

        pill.innerHTML = '';
        if (hint) {
            pill.appendChild(document.createTextNode('Drop \u2192 '));
            const codeEl = document.createElement('code');
            codeEl.textContent = hint.dsl;
            pill.appendChild(codeEl);
            pill.appendChild(document.createTextNode(` (${dragSession.ctx.scopeLabel})`));
        } else {
            pill.textContent = `Drag ${dragSession.nodeName} near a sibling or edge`;
        }
    } else {
        pill.textContent = `Dragging ${dragSession.nodeName}...`;
    }
}

async function handleDragMouseUp(e) {
    if (!dragSession) return;
    const session = dragSession;
    const wasActive = session.active;
    cleanupDragVisuals();
    dragSession = null;

    if (!wasActive) {
        window.__isNodeDragging = false;
        return;
    }

    setTimeout(() => {
        window.__isNodeDragging = false;
    }, 100);

    try {
        const ctx = session.ctx || (session.ctxPromise ? await session.ctxPromise : null);
        if (!ctx) return;
        const hint = inferDragLayoutHint(e.clientX, e.clientY, ctx) || session.lastHint;
        if (hint) {
            await applySynthesizedDragHint(ctx.scopeType, ctx.scopeGroupName, session.nodeName, hint);
        }
    } catch (err) {
        console.error('Drag-to-layout failed:', err);
    }
}

function handleDragKeyDown(e) {
    if (e.key === 'Escape' && dragSession && dragSession.active) {
        cancelNodeDrag();
        showToast('Drag cancelled');
    }
}

// =============================================================================
// Interactive Inspector UI & SVG Click Handling
// =============================================================================

export function initVisualEditor() {
    const graphContainer = document.getElementById('diagrammer-graph');
    if (!graphContainer) return;

    // Listen for clicks & drag-to-layout inside rendered SVG
    graphContainer.removeEventListener('click', handleGraphClick);
    graphContainer.addEventListener('click', handleGraphClick);
    graphContainer.removeEventListener('dblclick', handleGraphDblClick);
    graphContainer.addEventListener('dblclick', handleGraphDblClick);
    graphContainer.removeEventListener('mousedown', handleNodeMouseDown);
    graphContainer.addEventListener('mousedown', handleNodeMouseDown);

    if (!dragListenersBound) {
        dragListenersBound = true;
        window.addEventListener('mousemove', handleDragMouseMove);
        window.addEventListener('mouseup', handleDragMouseUp);
        window.addEventListener('keydown', handleDragKeyDown);
    }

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
    if (window.__isGraphPanning || window.__isNodeDragging) return;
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

    // Check if clicked a group container
    const groupEl = e.target.closest('.dl-group, [data-group-name], g.cluster');
    if (groupEl) {
        e.stopPropagation();
        const groupName = extractGroupName(groupEl);
        if (groupName) {
            selectGroup(groupName, groupEl);
            return;
        }
    }

    // Clicked background -> clear selection
    if (e.target === graphContainer || (e.target.tagName && e.target.tagName.toLowerCase() === 'svg') || e.target.classList.contains('graph-viewport')) {
        closeInspector();
    }
}

function extractGroupName(el) {
    if (!el) return null;
    if (el.dataset && el.dataset.groupName) return el.dataset.groupName;
    if (el.id && el.id.startsWith('group-')) return el.id.slice('group-'.length);
    const title = el.querySelector('title');
    if (title && title.textContent) {
        const raw = title.textContent.trim();
        return raw.startsWith('cluster_') ? raw.slice('cluster_'.length) : raw;
    }
    return null;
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

async function selectGroup(groupName, element) {
    clearHighlights();
    selectedElement = { type: 'group', id: groupName, element };
    if (element) {
        element.classList.add('visual-selected-group');
    }
    await showGroupInspector(groupName);
}

function clearHighlights() {
    document.querySelectorAll('.visual-selected-node').forEach(el => el.classList.remove('visual-selected-node'));
    document.querySelectorAll('.visual-selected-edge').forEach(el => el.classList.remove('visual-selected-edge'));
    document.querySelectorAll('.visual-selected-group').forEach(el => el.classList.remove('visual-selected-group'));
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
            <div class="inspector-layout-section" id="inspector-node-layout-section"></div>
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
                await refreshNodeLayoutSection();
                showToast(`Renamed node '${oldName}' to '${vertex.name}'`);
            }
        }
    };

    saveBtn.onclick = async () => {
        const newName = nameInput.value.trim();
        const didRename = Boolean(newName && newName !== vertex.name);
        if (didRename) {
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
            if (didRename) {
                const oldName = vertex.name;
                vertex.name = newName;
                const idx = otherNodes.indexOf(newName);
                if (idx !== -1) otherNodes.splice(idx, 1);
                otherNodes.push(oldName);
            }
            const titleEl = bar.querySelector('.inspector-title');
            if (titleEl) titleEl.textContent = vertex.name;
            checkNameValidity();
            if (didRename) await refreshNodeLayoutSection();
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

    // Populate group-aware Layout Hints section for this node
    async function refreshNodeLayoutSection(providedAst = null) {
        const layoutSectionEl = document.getElementById('inspector-node-layout-section');
        if (!layoutSectionEl) return;
        const activeAst = providedAst || await getCurrentAst();
        const scope = findOwningScopeForTarget(activeAst, vertex.name, 'node');
        renderTargetLayoutSection(layoutSectionEl, {
            scope,
            targetId: vertex.name,
            sectionTitle: 'Layout Hints',
            onMutated: async () => {
                const freshAst = await getCurrentAst();
                const freshV = findVertex(freshAst, vertex.name) || { name: vertex.name };
                const freshOthers = getAllNodeNames(freshAst).filter(n => n !== vertex.name);
                await showNodeInspector(freshV, freshOthers);
            }
        });
    }
    await refreshNodeLayoutSection(ast);
}

function renderTargetLayoutSection(containerEl, { scope, targetId, sectionTitle, onMutated }) {
    containerEl.innerHTML = '';

    // Header + clickable Scope Pill
    const headerRow = document.createElement('div');
    headerRow.className = 'inspector-layout-header';

    const titleSpan = document.createElement('span');
    titleSpan.className = 'inspector-layout-header-title';
    titleSpan.textContent = sectionTitle || 'Layout Hints';

    const scopeBtn = document.createElement('button');
    scopeBtn.type = 'button';
    scopeBtn.className = 'inspector-scope-pill';
    scopeBtn.id = 'inspector-layout-scope-pill';
    scopeBtn.textContent = `Scope: ${scope.scopeLabel}`;
    scopeBtn.title = `Open ${scope.scopeLabel} container layout settings`;
    scopeBtn.addEventListener('click', () => {
        if (scope.scopeType === 'root') {
            showRootLayoutInspector();
        } else if (scope.scopeGroupName) {
            showGroupInspector(scope.scopeGroupName);
        }
    });

    headerRow.appendChild(titleSpan);
    headerRow.appendChild(scopeBtn);
    containerEl.appendChild(headerRow);

    // 1-click Flow & Compass Wall Pin Grid
    const pinGrid = document.createElement('div');
    pinGrid.className = 'inspector-pin-grid';
    const pins = [
        { key: 'first', label: 'First', title: 'Pin to leading rank (first)' },
        { key: 'last', label: 'Last', title: 'Pin to terminal rank (last)' },
        { key: 'north', label: 'N', title: 'Anchor to North (top) wall' },
        { key: 'south', label: 'S', title: 'Anchor to South (bottom) wall' },
        { key: 'west', label: 'W', title: 'Anchor to West (left) wall' },
        { key: 'east', label: 'E', title: 'Anchor to East (right) wall' }
    ];
    for (const pin of pins) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'inspector-pin-btn';
        btn.dataset.layoutPin = pin.key;
        btn.textContent = pin.label;
        btn.title = pin.title;
        if (hasUnaryPin(scope.container, targetId, pin.key)) {
            btn.classList.add('is-active');
        }
        btn.addEventListener('click', async () => {
            await toggleLayoutPin(scope.scopeType, scope.scopeGroupName, targetId, pin.key);
            if (onMutated) await onMutated();
        });
        pinGrid.appendChild(btn);
    }
    containerEl.appendChild(pinGrid);

    // Active constraints mentioning this target in owning scope
    const allConstraints = (scope.container && scope.container.layout && Array.isArray(scope.container.layout.constraints))
        ? scope.container.layout.constraints
        : [];
    const matchingEntries = [];
    allConstraints.forEach((c, idx) => {
        if (constraintMentionsTarget(c, targetId)) {
            matchingEntries.push({ c, idx });
        }
    });

    const listEl = document.createElement('div');
    listEl.className = 'inspector-edge-list';
    listEl.id = 'inspector-target-constraints-list';
    if (matchingEntries.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'inspector-empty-edges';
        empty.textContent = `No hints in ${scope.scopeLabel} yet`;
        listEl.appendChild(empty);
    } else {
        for (const { c, idx } of matchingEntries) {
            const item = document.createElement('div');
            item.className = 'inspector-edge-item';
            const textSpan = document.createElement('span');
            textSpan.textContent = formatLayoutConstraint(c);
            const delBtn = document.createElement('button');
            delBtn.type = 'button';
            delBtn.className = 'inspector-edge-del-btn';
            delBtn.title = 'Remove layout hint';
            delBtn.textContent = '\u00d7';
            delBtn.addEventListener('click', async () => {
                await removeLayoutConstraint(scope.scopeType, scope.scopeGroupName, idx);
                if (onMutated) await onMutated();
            });
            item.appendChild(textSpan);
            item.appendChild(delBtn);
            listEl.appendChild(item);
        }
    }
    containerEl.appendChild(listEl);

    // Relative constraint adder strictly scoped to direct siblings in the owning container
    if (scope.siblings.length > 0) {
        const addRow = document.createElement('div');
        addRow.className = 'inspector-layout-add-row';

        const relSelect = document.createElement('select');
        relSelect.id = 'inspector-layout-rel-select';
        const relations = [
            { val: 'before', label: 'before' },
            { val: 'after', label: 'after' },
            { val: 'align', label: 'align with' },
            { val: 'adjacent', label: 'adjacent to' },
            { val: 'together', label: 'together with' }
        ];
        for (const r of relations) {
            const opt = document.createElement('option');
            opt.value = r.val;
            opt.textContent = r.label;
            relSelect.appendChild(opt);
        }

        const sibSelect = document.createElement('select');
        sibSelect.id = 'inspector-layout-sibling-select';
        for (const sib of scope.siblings) {
            const opt = document.createElement('option');
            opt.value = sib;
            opt.textContent = sib;
            sibSelect.appendChild(opt);
        }

        const addBtn = document.createElement('button');
        addBtn.type = 'button';
        addBtn.className = 'inspector-btn inspector-btn-connect';
        addBtn.id = 'inspector-layout-add-hint-btn';
        addBtn.textContent = '+ Hint';
        addBtn.addEventListener('click', async () => {
            const ok = await addLayoutConstraint(
                scope.scopeType,
                scope.scopeGroupName,
                relSelect.value,
                targetId,
                sibSelect.value
            );
            if (ok && onMutated) await onMutated();
        });

        addRow.appendChild(relSelect);
        addRow.appendChild(sibSelect);
        addRow.appendChild(addBtn);
        containerEl.appendChild(addRow);
    }
}

function renderContainerLayoutSection(containerEl, { container, scopeType, scopeGroupName, sectionTitle, onMutated }) {
    containerEl.innerHTML = '';

    const members = getContainerDirectMembers(container);
    const layout = container && container.layout ? container.layout : {};
    const constraints = Array.isArray(layout.constraints) ? layout.constraints : [];

    // Header
    const headerRow = document.createElement('div');
    headerRow.className = 'inspector-layout-header';
    const titleSpan = document.createElement('span');
    titleSpan.className = 'inspector-layout-header-title';
    titleSpan.textContent = sectionTitle;
    const countSpan = document.createElement('span');
    countSpan.style.fontSize = '10px';
    countSpan.style.color = 'var(--text-muted, #94a3b8)';
    countSpan.textContent = `${members.all.length} direct member${members.all.length === 1 ? '' : 's'}`;
    headerRow.appendChild(titleSpan);
    headerRow.appendChild(countSpan);
    containerEl.appendChild(headerRow);

    // Direction dropdown
    const dirField = document.createElement('div');
    dirField.className = 'inspector-field';
    const dirLabel = document.createElement('label');
    dirLabel.textContent = 'Flow Direction:';
    const dirSelect = document.createElement('select');
    dirSelect.id = 'inspector-container-direction';
    const currentDir = (layout.direction || (scopeType === 'root' ? container.direction : '') || '').toLowerCase();
    const dirOptions = [
        { val: '', label: scopeType === 'root' ? '(default top-down)' : '(inherit)' },
        { val: 'top-down', label: 'top-down (td)' },
        { val: 'left-right', label: 'left-right (lr)' }
    ];
    let normalizedCurrent = '';
    if (currentDir === 'lr' || currentDir === 'left-right' || currentDir === 'landscape' || currentDir === 'horizontal') {
        normalizedCurrent = 'left-right';
    } else if (currentDir === 'td' || currentDir === 'top-down' || currentDir === 'portrait' || currentDir === 'vertical') {
        normalizedCurrent = 'top-down';
    }
    for (const d of dirOptions) {
        const opt = document.createElement('option');
        opt.value = d.val;
        opt.textContent = d.label;
        if (normalizedCurrent === d.val) opt.selected = true;
        dirSelect.appendChild(opt);
    }
    dirField.appendChild(dirLabel);
    dirField.appendChild(dirSelect);
    containerEl.appendChild(dirField);

    // Spacing grid: rank-separation & node-separation
    const spacingGrid = document.createElement('div');
    spacingGrid.className = 'inspector-layout-settings-grid';

    const rankField = document.createElement('div');
    rankField.className = 'inspector-field';
    const rankLabel = document.createElement('label');
    rankLabel.textContent = 'rank-separation:';
    const rankInput = document.createElement('input');
    rankInput.type = 'number';
    rankInput.min = '0';
    rankInput.step = '5';
    rankInput.id = 'inspector-container-ranksep';
    rankInput.placeholder = 'e.g. 60';
    rankInput.value = layout.ranksep || '';
    rankField.appendChild(rankLabel);
    rankField.appendChild(rankInput);

    const nodeField = document.createElement('div');
    nodeField.className = 'inspector-field';
    const nodeLabel = document.createElement('label');
    nodeLabel.textContent = 'node-separation:';
    const nodeInput = document.createElement('input');
    nodeInput.type = 'number';
    nodeInput.min = '0';
    nodeInput.step = '5';
    nodeInput.id = 'inspector-container-nodesep';
    nodeInput.placeholder = 'e.g. 40';
    nodeInput.value = layout.nodesep || '';
    nodeField.appendChild(nodeLabel);
    nodeField.appendChild(nodeInput);

    spacingGrid.appendChild(rankField);
    spacingGrid.appendChild(nodeField);
    containerEl.appendChild(spacingGrid);

    // Apply settings button
    const applyBtn = document.createElement('button');
    applyBtn.type = 'button';
    applyBtn.className = 'inspector-btn inspector-btn-save';
    applyBtn.id = 'inspector-container-layout-apply-btn';
    applyBtn.textContent = 'Apply Layout Settings';
    applyBtn.addEventListener('click', async () => {
        await updateContainerLayoutSettings(scopeType, scopeGroupName, {
            direction: dirSelect.value,
            ranksep: rankInput.value,
            nodesep: nodeInput.value
        });
        if (onMutated) await onMutated();
    });
    containerEl.appendChild(applyBtn);

    // Active constraints list in this container
    const listLabel = document.createElement('label');
    listLabel.style.fontSize = '11px';
    listLabel.style.color = 'var(--text-secondary)';
    listLabel.style.fontWeight = '500';
    listLabel.textContent = `Scoped Hints (${constraints.length}):`;
    containerEl.appendChild(listLabel);

    const listEl = document.createElement('div');
    listEl.className = 'inspector-edge-list';
    listEl.id = 'inspector-container-constraints-list';
    if (constraints.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'inspector-empty-edges';
        empty.textContent = 'No layout hints declared in this scope';
        listEl.appendChild(empty);
    } else {
        constraints.forEach((c, idx) => {
            const item = document.createElement('div');
            item.className = 'inspector-edge-item';
            const textSpan = document.createElement('span');
            textSpan.textContent = formatLayoutConstraint(c);
            const delBtn = document.createElement('button');
            delBtn.type = 'button';
            delBtn.className = 'inspector-edge-del-btn';
            delBtn.title = 'Remove layout hint';
            delBtn.textContent = '\u00d7';
            delBtn.addEventListener('click', async () => {
                await removeLayoutConstraint(scopeType, scopeGroupName, idx);
                if (onMutated) await onMutated();
            });
            item.appendChild(textSpan);
            item.appendChild(delBtn);
            listEl.appendChild(item);
        });
    }
    containerEl.appendChild(listEl);

    // Add hint builder strictly restricted to direct members of this container
    if (members.all.length > 0) {
        const addBox = document.createElement('div');
        addBox.className = 'inspector-field';
        const addLbl = document.createElement('label');
        addLbl.textContent = 'Add Scoped Hint:';
        addBox.appendChild(addLbl);

        const row1 = document.createElement('div');
        row1.className = 'inspector-layout-add-row';

        const kindSelect = document.createElement('select');
        kindSelect.id = 'inspector-container-hint-kind';
        const kindOptions = [
            { val: 'before', label: 'before (A before B)', binary: true },
            { val: 'after', label: 'after (A after B)', binary: true },
            { val: 'align', label: 'align (A, B)', binary: true },
            { val: 'adjacent', label: 'adjacent (A, B)', binary: true },
            { val: 'together', label: 'together (A, B)', binary: true },
            { val: 'first', label: 'first (A)', binary: false },
            { val: 'last', label: 'last (A)', binary: false },
            { val: 'north', label: 'north / top (A)', binary: false },
            { val: 'south', label: 'south / bottom (A)', binary: false },
            { val: 'west', label: 'west / left (A)', binary: false },
            { val: 'east', label: 'east / right (A)', binary: false }
        ];
        for (const k of kindOptions) {
            const opt = document.createElement('option');
            opt.value = k.val;
            opt.textContent = k.label;
            kindSelect.appendChild(opt);
        }
        row1.appendChild(kindSelect);
        addBox.appendChild(row1);

        const row2 = document.createElement('div');
        row2.className = 'inspector-layout-add-row';

        const primarySelect = document.createElement('select');
        primarySelect.id = 'inspector-container-hint-primary';
        const secondarySelect = document.createElement('select');
        secondarySelect.id = 'inspector-container-hint-secondary';

        for (const m of members.all) {
            const opt1 = document.createElement('option');
            opt1.value = m;
            opt1.textContent = members.groups.includes(m) ? `[Group] ${m}` : m;
            primarySelect.appendChild(opt1);

            const opt2 = document.createElement('option');
            opt2.value = m;
            opt2.textContent = members.groups.includes(m) ? `[Group] ${m}` : m;
            secondarySelect.appendChild(opt2);
        }
        if (members.all.length >= 2) {
            secondarySelect.selectedIndex = 1;
        }

        function syncSecondaryVisibility() {
            const chosen = kindOptions.find(k => k.val === kindSelect.value);
            const isBinary = chosen ? chosen.binary : false;
            secondarySelect.style.display = isBinary ? '' : 'none';
        }
        kindSelect.addEventListener('change', syncSecondaryVisibility);
        syncSecondaryVisibility();

        const addBtn = document.createElement('button');
        addBtn.type = 'button';
        addBtn.className = 'inspector-btn inspector-btn-connect';
        addBtn.id = 'inspector-container-hint-add-btn';
        addBtn.textContent = '+ Add';
        addBtn.addEventListener('click', async () => {
            const chosen = kindOptions.find(k => k.val === kindSelect.value);
            const isBinary = chosen ? chosen.binary : false;
            const ok = await addLayoutConstraint(
                scopeType,
                scopeGroupName,
                kindSelect.value,
                primarySelect.value,
                isBinary ? secondarySelect.value : null
            );
            if (ok && onMutated) await onMutated();
        });

        row2.appendChild(primarySelect);
        row2.appendChild(secondarySelect);
        row2.appendChild(addBtn);
        addBox.appendChild(row2);
        containerEl.appendChild(addBox);
    }
}

export async function showGroupInspector(groupName) {
    const ast = await getCurrentAst();
    const entry = findGroupEntry(ast, groupName);
    if (!entry) {
        showToast(`Group '${groupName}' not found`, true);
        return;
    }

    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge" style="background:#8b5cf6;color:#fff;">Group</span>
            <span class="inspector-title" id="inspector-group-title"></span>
            <button type="button" class="inspector-close-btn" id="inspector-group-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div class="inspector-layout-section" style="border-top:none;padding-top:0;margin-top:0;" id="inspector-group-parent-layout"></div>
            <div class="inspector-layout-section" id="inspector-group-internal-layout"></div>
        </div>
    `;

    const titleEl = document.getElementById('inspector-group-title');
    const closeBtn = document.getElementById('inspector-group-close-btn');
    if (titleEl) {
        titleEl.textContent = entry.label && entry.label !== entry.name
            ? `${entry.name} (${entry.label})`
            : entry.name;
    }
    if (closeBtn) closeBtn.addEventListener('click', () => closeInspector());

    // 1. Group's own placement inside its parent container
    const parentLayoutEl = document.getElementById('inspector-group-parent-layout');
    if (parentLayoutEl) {
        const parentScope = findOwningScopeForTarget(ast, entry.name, 'group');
        renderTargetLayoutSection(parentLayoutEl, {
            scope: parentScope,
            targetId: entry.name,
            sectionTitle: 'Placement in Parent Scope',
            onMutated: async () => { await showGroupInspector(entry.name); }
        });
    }

    // 2. Group's internal layout { ... } for direct children
    const internalLayoutEl = document.getElementById('inspector-group-internal-layout');
    if (internalLayoutEl) {
        renderContainerLayoutSection(internalLayoutEl, {
            container: entry.group,
            scopeType: 'group',
            scopeGroupName: entry.name,
            sectionTitle: `Internal Layout (${entry.name})`,
            onMutated: async () => { await showGroupInspector(entry.name); }
        });
    }
}

export async function showRootLayoutInspector() {
    clearHighlights();
    const ast = await getCurrentAst();
    const groups = findAllGroups(ast);

    const bar = ensureInspectorBar();
    bar.classList.remove('is-hidden');

    bar.innerHTML = `
        <div class="inspector-header">
            <span class="inspector-badge" style="background:#0284c7;color:#fff;">Layout</span>
            <span class="inspector-title">Root Canvas</span>
            <button type="button" class="inspector-close-btn" id="inspector-root-layout-close-btn">&times;</button>
        </div>
        <div class="inspector-body">
            <div id="inspector-root-group-switcher" style="display:none;"></div>
            <div class="inspector-layout-section" style="border-top:none;padding-top:0;margin-top:0;" id="inspector-root-layout-body"></div>
        </div>
    `;

    const closeBtn = document.getElementById('inspector-root-layout-close-btn');
    if (closeBtn) closeBtn.addEventListener('click', () => closeInspector());

    const switcherEl = document.getElementById('inspector-root-group-switcher');
    if (switcherEl && groups.length > 0) {
        switcherEl.style.display = '';
        const lbl = document.createElement('label');
        lbl.style.fontSize = '11px';
        lbl.style.color = 'var(--text-secondary)';
        lbl.style.display = 'block';
        lbl.style.marginBottom = '4px';
        lbl.textContent = 'Group Scopes (click to edit group layout):';
        const chips = document.createElement('div');
        chips.className = 'inspector-group-chips';
        for (const g of groups) {
            const chip = document.createElement('button');
            chip.type = 'button';
            chip.className = 'inspector-group-chip';
            chip.dataset.groupScopeChip = g.name;
            chip.textContent = g.name;
            chip.addEventListener('click', () => showGroupInspector(g.name));
            chips.appendChild(chip);
        }
        switcherEl.appendChild(lbl);
        switcherEl.appendChild(chips);
    }

    const bodyEl = document.getElementById('inspector-root-layout-body');
    if (bodyEl) {
        renderContainerLayoutSection(bodyEl, {
            container: ast,
            scopeType: 'root',
            scopeGroupName: null,
            sectionTitle: 'Root Layout Settings & Hints',
            onMutated: async () => { await showRootLayoutInspector(); }
        });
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
    window.openRootLayoutInspector = showRootLayoutInspector;
    window.openGroupLayoutInspector = showGroupInspector;
    window.inferDragLayoutHint = inferDragLayoutHint;
    window.showAddNodeDialog = showAddNodeDialog;
    window.showAddGroupDialog = showAddGroupDialog;
    window.startConnectMode = startConnectMode;
    window.cancelConnectMode = cancelConnectMode;
    window.visualCancelConnect = cancelConnectMode;
    window.visualDeleteEdge = deleteEdge;
    window.visualReverseEdge = reverseEdge;
}

