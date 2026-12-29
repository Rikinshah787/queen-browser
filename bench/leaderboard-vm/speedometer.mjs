// Runs inside the VM, from ~/lb/repo so that it finds Playwright. Speedometer 3.1 in Servo, WebKit and Firefox builds for Linux.
// usage: node speedometer.mjs SPEEDOMETER_FOLDER RUNS
import { createRequire } from 'node:module'
import { createServer } from 'node:http'
import { spawn } from 'node:child_process'
import { createReadStream, statSync } from 'node:fs'
import { join, extname, normalize } from 'node:path'
import { homedir } from 'node:os'
import { setTimeout as sleep } from 'node:timers/promises'
const pw = createRequire(process.cwd() + '/')('playwright')
const [root, runs = '3', only] = process.argv.slice(2), T = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.json': 'application/json' }
const server = createServer((q, r) => { let f = normalize(join(root, decodeURIComponent(q.url.split('?')[0]))); try { if (statSync(f).isDirectory()) f = join(f, 'index.html'); statSync(f); r.writeHead(200, { 'content-type': T[extname(f)] || 'application/octet-stream' }); createReadStream(f).pipe(r) } catch { r.writeHead(404); r.end() } })
await new Promise(r => server.listen(0, '127.0.0.1', r))
const url = `http://127.0.0.1:${server.address().port}/?startAutomatically`
const poll = `(()=>{const m=globalThis.benchmarkClient&&globalThis.benchmarkClient.metrics;return m&&m.Score?m.Score.mean:0})()`
const wait = async js => { for (let i = 0; i < 300; i++) { await sleep(2000); const v = await js(poll); if (v) return v } throw Error('time limit') }
async function servo() {
  const port = 19800 + Math.floor(Math.random() * 100), p = spawn(join(homedir(), 'lb/servo/servoshell'), ['--headless', '--window-size=1440x900', '--webdriver', String(port), 'about:blank'], { stdio: 'ignore' })
  const call = async (path, body) => { const r = await fetch(`http://127.0.0.1:${port}${path}`, { method: body ? 'POST' : 'GET', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }); const { value } = await r.json(); if (!r.ok) throw Error(value?.message); return value }
  try { for (let i = 0; i < 100; i++) try { await call('/status'); break } catch { await sleep(100) }
    const s = '/session/' + (await call('/session', { capabilities: {} })).sessionId; await call(s + '/url', { url }); return await wait(x => call(s + '/execute/sync', { script: 'return ' + x, args: [] })) } finally { p.kill('SIGKILL') }
}
const play = (kind, opt = {}) => async () => { const b = await pw[kind].launch(opt); try { const p = await b.newPage({ viewport: { width: 1440, height: 900 } }); await p.goto(url); return await wait(x => p.evaluate(x)) } finally { await b.close() } }
const E = { servo, webkit: play('webkit'), firefox: play('firefox') }
for (let r = 0; r < +runs; r++) for (const k of Object.keys(E)) if (!only || only.split(',').includes(k)) { try { console.log(JSON.stringify({ engine: k, run: r, score: +(await E[k]()).toFixed(2) })) } catch (e) { console.log(JSON.stringify({ engine: k, run: r, error: e.message.slice(0, 200) })) } }
server.close(); process.exit(0)
