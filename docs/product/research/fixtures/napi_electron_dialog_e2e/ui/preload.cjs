const { contextBridge, ipcRenderer } = require('electron');
// Narrow, typed surface. No generic invoke, no secrets, no raw addon.
contextBridge.exposeInMainWorld('qaspa', {
  requestPayment: (i) => ipcRenderer.invoke('payment:request', { destination: String(i.destination), amount: String(i.amount), maxFee: String(i.maxFee) }),
  confirmPayment: (token) => ipcRenderer.invoke('payment:confirm', String(token)),
});
