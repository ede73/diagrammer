import { getHTMLElement } from './uiComponentAccess.js';

export function removeOldVisualizations() {
    const element = getHTMLElement('diagrammer-graph');
    if (element) {
        removeAllChildNodes(element);
    }
}

export function removeAllChildNodes(parent) {
    while (parent && parent.firstChild) {
        parent.removeChild(parent.firstChild);
    }
}
