import { makeHTTPGet, makeHTTPPost } from './ajax.js';
import { getInputElement, setError } from './uiComponentAccess.js';
import { getSavedGraphs, getSavedFilesAsOptionList } from './localStorage.js';

function isStandaloneClientMode() {
    return (
        typeof window !== 'undefined' &&
        (window.__DIAGRAMMER_STANDALONE__ === true || window.location.protocol === 'file:')
    );
}

function mergeImportedGraphs(importedGraphs) {
    let overwritten = false;
    const savedGraphs = getSavedGraphs();
    for (const attr in importedGraphs) {
        if (Object.prototype.hasOwnProperty.call(importedGraphs, attr)) {
            if (attr in savedGraphs && savedGraphs[attr] !== importedGraphs[attr]) {
                console.error(`Local "save" ${attr} overwritten by imported graph, if error, do not export`);
                overwritten = true;
            }
            savedGraphs[attr] = importedGraphs[attr];
        }
    }
    localStorage.setItem('graphs', JSON.stringify(savedGraphs));
    const e = getInputElement('diagrammer-saved');
    if (e) {
        e.innerHTML = getSavedFilesAsOptionList();
    }
    if (overwritten) {
        alert('Imported! Some local saves were overwritten by the imported JSON.');
    }
}

export function exportGraphs() {
    const payload = JSON.stringify(getSavedGraphs(), null, 2);
    if (isStandaloneClientMode()) {
        const blob = new Blob([payload], { type: 'application/json;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = 'diagrammer-graphs.json';
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        setTimeout(() => URL.revokeObjectURL(url), 1000);
        return;
    }
    makeHTTPPost('/saveExport', payload, () => {
        alert('Exported');
    }, (statusCode, statusText, responseText) => {
        const error = `Failed exporting, error:(${responseText}) Status:(${statusText})`;
        setError(error);
        alert(error);
    });
}

export function importGraphs() {
    if (isStandaloneClientMode()) {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = '.json,application/json';
        input.onchange = () => {
            const file = input.files && input.files[0];
            if (!file) return;
            const reader = new FileReader();
            reader.onload = () => {
                try {
                    const parsed = JSON.parse(String(reader.result || '{}'));
                    mergeImportedGraphs(parsed);
                } catch (err) {
                    const msg = `Failed parsing imported JSON: ${err}`;
                    setError(msg);
                    alert(msg);
                }
            };
            reader.readAsText(file);
        };
        input.click();
        return;
    }
    makeHTTPGet('/loadExport', (importedGraphs) => {
        mergeImportedGraphs(importedGraphs);
    }, (statusCode, statusText, responseText) => {
        const error = `Error:${responseText}  Status: ${statusText}`;
        setError(error);
        alert(error);
    }, 'application/json; charset=utf-8', 'json');
}
