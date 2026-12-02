export function makeHTTPPost(url, data, successCallback, errorCallback) {
    fetch(url, {
        method: 'POST',
        cache: 'no-store',
        headers: { 'Content-Type': 'application/json; charset=utf-8' },
        body: data,
    })
        .then(async (resp) => {
            const ct = resp.headers.get('content-type') || '';
            const text = await resp.text();
            if (!resp.ok) {
                if (errorCallback) errorCallback(resp.status, resp.statusText, text);
                return;
            }
            if (ct === 'image/png') {
                successCallback(text);
            } else {
                successCallback(String(text));
            }
        })
        .catch((err) => {
            if (errorCallback) errorCallback(0, String(err), String(err));
        });
}

export function makeHTTPGet(url, successCallback, errorCallback, contentType, dataType) {
    const headers = contentType ? { 'Content-Type': contentType } : {};
    fetch(url, { method: 'GET', cache: 'no-store', headers })
        .then(async (resp) => {
            const text = await resp.text();
            if (!resp.ok) {
                if (errorCallback) errorCallback(resp.status, resp.statusText, text);
                return;
            }
            if (dataType === 'json') {
                try {
                    successCallback(JSON.parse(text));
                } catch (e) {
                    if (errorCallback) errorCallback(resp.status, 'JSON parse error', String(e));
                }
            } else {
                successCallback(text);
            }
        })
        .catch((err) => {
            if (errorCallback) errorCallback(0, String(err), String(err));
        });
}
