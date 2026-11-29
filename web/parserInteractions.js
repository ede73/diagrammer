import { getError, getInputElement, getSelectedVisualizer, setError, setVisualizer, isLockHintsEnabled } from './uiComponentAccess.js';
import { makeHTTPPost } from './ajax.js';
import { getLogicalFiles } from './localStorage.js';
let wasmModule = null;
let wasmInitPromise = null;
async function loadWasm() {
    if (wasmModule)
        return wasmModule;
    if (!wasmInitPromise) {
        wasmInitPromise = (async () => {
            try {
                const mod = await import('../build/wasm/diagrammer_core.js');
                await mod.default('../build/wasm/diagrammer_core_bg.wasm');
                wasmModule = mod;
                console.debug('Diagrammer Rust WebAssembly core successfully initialized in browser!');
                return wasmModule;
            }
            catch (e) {
                console.warn('WASM module failed to initialize, falling back to server endpoint:', e);
                return null;
            }
        })();
    }
    return wasmInitPromise;
}
if (typeof window !== 'undefined') {
    loadWasm().catch(() => { });
}

export async function generateForVisualizer(input, visualizer) {
    const wasm = await loadWasm();
    if (wasm) {
        return wasm.wasm_parse_and_generate(input, visualizer);
    }
    return new Promise((resolve, reject) => {
        makeHTTPPost(`/parse?visualizer=${encodeURIComponent(visualizer)}`, input, (res) => {
            resolve(res);
        }, (status, statusText, text) => {
            reject(new Error(text || statusText));
        });
    });
}

function extractScriptVisualizer(diagrammerCode) {
    const match = diagrammerCode.match(/(?:^|\n)\s*(?:generator|visualizer)\s+([A-Za-z0-9_]+)/i);
    return match ? match[1].toLowerCase() : null;
}
export function parse(diagrammerCode, successCallback, failureCallback, preferScriptSpecifiedVisualizer = false, filename = null) {
    if (preferScriptSpecifiedVisualizer && !isLockHintsEnabled()) {
        const scriptVisualizer = extractScriptVisualizer(diagrammerCode) || 'layered';
        setVisualizer(scriptVisualizer);
        console.debug(`  .. changed visualizer to: ${scriptVisualizer}`);
    }
    const visualizer = getSelectedVisualizer();
    console.debug(`parse(${visualizer} ${preferScriptSpecifiedVisualizer ? 'preferScriptSpecifiedVisualizer' : ''})`);
    if (!visualizer) {
        throw new Error('Visualizer not defined');
    }
    if (wasmModule) {
        try {
            const filesJson = JSON.stringify(getLogicalFiles());
            const result = wasmModule.wasm_parse_and_generate_with_files
                ? wasmModule.wasm_parse_and_generate_with_files(diagrammerCode, visualizer, filesJson)
                : wasmModule.wasm_parse_and_generate(diagrammerCode, visualizer);
            const resultElem = getInputElement('diagrammer-result');
            if (resultElem) {
                resultElem.value = result;
            }
            setError('');
            try {
                successCallback(getSelectedVisualizer());
            }
            catch (ex) {
                setError(`Parsing went ok, but visualization failed: ${getError()} and ${String(ex)}`);
            }
            return;
        }
        catch (err) {
            const errStr = String(err);
            setError(errStr);
            failureCallback(errStr, new DOMException(errStr));
            throw err;
        }
    }
    loadWasm().then((wasm) => {
        if (wasm) {
            try {
                const filesJson = JSON.stringify(getLogicalFiles());
                const result = wasm.wasm_parse_and_generate_with_files
                    ? wasm.wasm_parse_and_generate_with_files(diagrammerCode, visualizer, filesJson)
                    : wasm.wasm_parse_and_generate(diagrammerCode, visualizer);
                const resultElem = getInputElement('diagrammer-result');
                if (resultElem) {
                    resultElem.value = result;
                }
                setError('');
                try {
                    successCallback(getSelectedVisualizer());
                }
                catch (ex) {
                    setError(`Parsing went ok, but visualization failed: ${getError()} and ${String(ex)}`);
                }
                return;
            }
            catch (err) {
                const errStr = String(err);
                setError(errStr);
                failureCallback(errStr, new DOMException(errStr));
                return;
            }
        }
        makeHTTPPost(`/parse?visualizer=${encodeURIComponent(visualizer)}`, diagrammerCode, (result) => {
            const resultElem = getInputElement('diagrammer-result');
            if (resultElem) {
                resultElem.value = result;
            }
            setError('');
            try {
                successCallback(getSelectedVisualizer());
            }
            catch (ex) {
                setError(`Parsing went ok, but visualization failed: ${getError()} and ${String(ex)}`);
            }
        }, (status, statusText, responseText) => {
            const err = `Rust engine error (${status}): ${responseText || statusText}`;
            setError(err);
            failureCallback(err, new DOMException(err));
        });
    });
}
