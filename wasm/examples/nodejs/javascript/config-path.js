const { homedir } = require('node:os');
const { join } = require('node:path');

module.exports = join(homedir(), '.qaspa-wasm-examples.json');
