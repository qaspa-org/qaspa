const $ = (id) => document.getElementById(id);
let current = null;
window.uiRequest = async (intent) => { // called by the test driver exactly like a button handler would
  current = await window.qaspa.requestPayment(intent);
  $('summary').innerText = JSON.stringify(current.summary, null, 1); $('confirm').disabled = false; return current;
};
$('confirm').onclick = async () => { $('result').innerText = JSON.stringify(await window.qaspa.confirmPayment(current.token).catch((e) => ({ error: String(e.message || e) }))); };
