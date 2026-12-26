document.body.innerHTML =
`<a href="index.html"><- Back</a> | Network: <span id="menu"></span><span id="actions"></span><br>&nbsp;<br>
`
//<div class="banner">
//    <img src="resources/ferris.svg" height="44px" />
//    <img src="resources/wasm.svg" height="44px" />
//    <img src="resources/kaspa.svg" height="44px" />
//</div>
+ document.body.innerHTML;

const networkText = Symbol('networkText');

function networkLabel(text) {
    return { [networkText]: String(text) };
}

function currentNetwork() {
    return window.location.hash.replace(/^#/,'') || 'mainnet';
}

// @ts-ignore
window.changeNetwork = (network) => {
    console.log("network",network);
    window.location.hash = network;
    location.reload();
}

function createMenu() {
    let menu = document.getElementById('menu');
    [ 'mainnet', 'testnet-10', 'testnet-11' ].forEach((network) => {
        if (network === currentNetwork()) {
            let el = document.createElement('text');
            el.innerHTML = ` [${network}] `;
            menu.appendChild(el);
        } else {
            
            let el = document.createElement('a');
            el.id = network;
            el.href = `javascript: changeNetwork("${network}")`;
            el.innerHTML = ` ${network} `;
            menu.appendChild(el);
        }
    });
}

document.addEventListener('DOMContentLoaded', () => {
    createMenu();
});

function disconnectHandler(rpc) {
    // @ts-ignore
    window.$rpc = rpc;
    let actions = document.getElementById('actions');
    actions.innerHTML = ` | <a href="javascript: disconnect()">Disconnect</a>`;
}

// @ts-ignore
window.disconnect = async function() {
    // @ts-ignore
    await $rpc.disconnect();
    document.getElementById('actions').innerHTML = ` | <a href="javascript: reconnect()">Reconnect</a>`;
}

// @ts-ignore
window.reconnect = async function() {
    document.getElementById('actions').innerHTML = ` | Connecting...`;
    // @ts-ignore
    await $rpc.connect();
    document.getElementById('actions').innerHTML = ` | <a href="javascript: disconnect()">Disconnect</a>`;
}

// Generate a random id
function randomId() {
    return (Math.round(Math.random()*1e8)).toString(16);
}

// Log to an element by its id
function logToId(id, ...args) {
    let el = document.getElementById(id);
    if (!el) {
        el = document.createElement('code');
        el.id = id;
        document.body.appendChild(el);
    }

    el.replaceChildren();
    appendLog(el, args);
}

// Clear the content of an element by its id
function clearId(id) {
    if (id) {
        let el = document.getElementById(id);
        if (el) {
            el.replaceChildren();
        }
    }
}

function log(...args) {
    let el = document.createElement('code');
    appendLog(el, args);
    document.body.appendChild(el);
}

function appendLog(el, args) {
    args.forEach((arg, index) => {
        if (index > 0) el.append(' ');
        if (arg?.[networkText] !== undefined) {
            el.append(textSpan('network', arg[networkText]));
        } else if (typeof arg === 'object') {
            el.append(formatJson(arg));
        } else if (arg !== undefined) {
            el.append(String(arg));
        }
    });
    el.append(document.createElement('br'));
}

function textSpan(className, text) {
    const span = document.createElement('span');
    span.className = className;
    span.textContent = text;
    return span;
}

function formatJson(json) {
    if (typeof json != 'string') {
        json = JSON.stringify(json, (k, v) => { return typeof v === "bigint" ? v.toString() + 'n' : v; }, 2);
    }
    json = json.replace(/"(\d+)n"/g,"$1n");
    const fragment = document.createDocumentFragment();
    let offset = 0;
    for (const token of json.matchAll(/("(\\u[a-zA-Z0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(true|false|null)\b|-?\d+(?:\.\d*)?(?:[eE][+\-]?\d+)?n?)/g)) {
        const match = token[0];
        fragment.append(json.slice(offset, token.index));
        var cls = 'number';
        if (/^"/.test(match)) {
            if (/:$/.test(match)) {
                cls = 'key';
            } else {
                cls = 'string';
            }
        } else if (/true|false/.test(match)) {
            cls = 'boolean';
        } else if (/null/.test(match)) {
            cls = 'null';
        }
        fragment.append(textSpan(cls, match));
        offset = token.index + match.length;
    }
    fragment.append(json.slice(offset));
    return fragment;
}

function stringify(json) {
    const container = document.createElement('div');
    container.append(formatJson(json));
    return container.innerHTML;
}

export { log, logToId, clearId, randomId, stringify, networkLabel, currentNetwork, disconnectHandler };
