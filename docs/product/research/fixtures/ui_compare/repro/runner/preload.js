"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
// Sandboxed preload: only `electron` may be required. Exposes a narrow, typed bridge.
const electron_1 = require("electron");
electron_1.contextBridge.exposeInMainWorld('qaspaDesktop', {
    vault: {
        capabilities: () => electron_1.ipcRenderer.invoke('vault:capabilities'),
        set: (k, v) => electron_1.ipcRenderer.invoke('vault:set', k, v),
        get: (k) => electron_1.ipcRenderer.invoke('vault:get', k),
        delete: (k) => electron_1.ipcRenderer.invoke('vault:delete', k),
    },
    onDeepLink(cb) {
        const h = (_e, url) => cb(url);
        electron_1.ipcRenderer.on('deeplink', h);
        electron_1.ipcRenderer.send('deeplink:ready');
        return () => { electron_1.ipcRenderer.removeListener('deeplink', h); };
    },
});
