// Isolated React DOM diagnostic. Usage: node ssr-store-check.mjs <spike-ts7/apps/app>
import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
const app = resolve(process.argv[2] ?? '.')
const requireFromApp = createRequire(resolve(app, 'package.json'))
const React = requireFromApp('react')
const { renderToString } = requireFromApp('react-dom/server')
const { createSendFormController } = await import(pathToFileURL(resolve(app, '../../packages/core/src/sendForm.ts')).href)
assert.match(readFileSync(resolve(app, 'app/send.tsx'), 'utf8'), /useSyncExternalStore\(c.subscribe, c.getState\)/, 'Review the hook call: the saved spike has changed.')
function Current() {
  const c = createSendFormController()
  const st = React.useSyncExternalStore(c.subscribe, c.getState)
  return React.createElement('span', null, st.status)
}
function WithPublicSnapshot() {
  const c = createSendFormController()
  const initialPublicState = c.getState()
  const st = React.useSyncExternalStore(c.subscribe, c.getState, () => initialPublicState)
  return React.createElement('span', null, st.status)
}
console.log('React', React.version, 'Node', process.version)
assert.throws(() => renderToString(React.createElement(Current)), error => {
  console.log('two arguments:', error.message)
  return /getServerSnapshot/.test(error.message)
})
const html = renderToString(React.createElement(WithPublicSnapshot))
assert.equal(html,'<span>editing</span>')
console.log('public snapshot:', html)

// Two independently constructed real spike controllers model request-local
// public initial state. This does not test Expo Router or browser hydration.
function renderPublicRequest(controller) {
  const publicSnapshot = controller.getState()
  function PublicView() {
    const state = React.useSyncExternalStore(controller.subscribe, controller.getState, () => publicSnapshot)
    return React.createElement('span', null, state.asset)
  }
  return renderToString(React.createElement(PublicView))
}
const requestA = createSendFormController({ asset: 'fixture-A' })
const requestB = createSendFormController({ asset: 'fixture-B' })
assert.equal(renderPublicRequest(requestA), '<span>fixture-A</span>')
assert.equal(renderPublicRequest(requestB), '<span>fixture-B</span>')
requestA.dispatch({ type: 'setAsset', value: 'fixture-A-updated' })
assert.equal(renderPublicRequest(requestA), '<span>fixture-A-updated</span>')
assert.equal(renderPublicRequest(requestB), '<span>fixture-B</span>')
console.log('two request-local public controllers: isolated')
