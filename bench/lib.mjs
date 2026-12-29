// Shared helpers. Node 22+ only (built-in fetch and WebSocket), no npm packages.
import { spawn, execFileSync } from 'node:child_process'
import { createServer } from 'node:http'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, createReadStream, writeFileSync } from 'node:fs'
import { join, resolve, extname, normalize, basename } from 'node:path'
import { cpus, totalmem, release } from 'node:os'
import { setTimeout as sleep } from 'node:timers/promises'

export { sleep }
export const HERE = import.meta.dirname
export const WORK = resolve(process.env.BENCH_WORK || join(HERE, '.work'))
export const now = () => performance.now()
export const sh = (cmd, ...args) => { try { return execFileSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 1 << 26 }).trim() } catch { return '' } }

export function median(v) { const s = [...v].sort((a, b) => a - b), m = s.length >> 1; return s.length ? (s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2) : null }
export function summary(v) {
  v = v.filter(Number.isFinite)
  if (!v.length) return { n: 0 }
  const med = median(v), min = Math.min(...v), max = Math.max(...v)
  return { n: v.length, median: +med.toFixed(3), min: +min.toFixed(3), max: +max.toFixed(3), spreadPct: +(100 * (max - min) / med).toFixed(1) }
}
// Our rule: A beats B only if the gap between medians is larger than the wider of the two spreads (highest minus lowest).
export function compare(a, b, higherWins) {
  if (!a.n || !b.n) return 'no data'
  const gap = Math.abs(a.median - b.median), spread = Math.max(a.max - a.min, b.max - b.min)
  return gap <= spread ? 'tie (gap is not larger than the spread)' : (a.median > b.median) === higherWins ? 'win' : 'loss'
}
// Small seeded generator, so that a random order can be reproduced from the seed in the result file.
export const random = seed => () => { seed = seed + 0x6D2B79F5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 2 ** 32 }
export function shuffle(list, rnd) { const a = [...list]; for (let i = a.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [a[i], a[j]] = [a[j], a[i]] } return a }

// ---- machine state -------------------------------------------------------------------------------
const seconds = t => t.split(/[:-]/).reduce((a, x) => a * 60 + +x, 0) // ps prints M:SS.cc
function table() { const m = new Map(); for (const l of sh('ps', '-Ao', 'pid=,ppid=,time=,comm=').split('\n')) { const x = l.trim().match(/^(\d+)\s+(\d+)\s+(\S+)\s+(.*)$/); if (x) m.set(+x[1], { ppid: +x[2], cpu: seconds(x[3]), cmd: x[4] }) } return m }
const OWNER = join(WORK, 'owner') // see macos/owner.c
// Process tree of one browser. For a WebKit app also its helpers, which macOS starts on the app's behalf.
export function tree(root, webkit, t = table()) {
  const set = new Set([root])
  for (let grew = true; grew;) { grew = false; for (const [pid, p] of t) if (!set.has(pid) && set.has(p.ppid)) { set.add(pid); grew = true } }
  if (webkit) for (const l of sh(OWNER, 'list').split('\n')) { const [pid, owner] = l.split(' ').map(Number); if (owner === root) set.add(pid) }
  return set
}
const ticks = () => cpus().reduce((a, { times: c }) => ({ busy: a.busy + c.user + c.sys + c.nice + c.irq, all: a.all + c.user + c.sys + c.nice + c.irq + c.idle }), { busy: 0, all: 0 })
// Average number of cores used by everything except the tested browser, this script and the window server (which draws for the browser).
export function meter() {
  const t0 = table(), a = ticks(), own0 = process.cpuUsage(), start = now()
  return tested => {
    const t1 = table(), b = ticks(), own = process.cpuUsage(own0), wall = (now() - start) / 1000
    let used = (own.user + own.system) / 1e6
    for (const [pid, p] of t1) if (tested?.has(pid) || /\/WindowServer$/.test(p.cmd)) used += p.cpu - (t0.get(pid)?.cpu ?? 0)
    return +Math.max(0, cpus().length * (b.busy - a.busy) / (b.all - a.all) - used / wall).toFixed(2)
  }
}
export function power() {
  const batt = sh('pmset', '-g', 'batt'), therm = sh('pmset', '-g', 'therm')
  return { at: new Date().toISOString(), power: /AC Power/.test(batt) ? 'mains' : 'battery', batteryPct: +(batt.match(/(\d+)%/)?.[1] ?? NaN), charging: /; charging/.test(batt),
    lowPowerMode: /lowpowermode\s+1/.test(sh('pmset', '-g')), thermalWarning: !/No thermal warning/.test(therm) || !/No performance warning/.test(therm) }
}
// Browsers stop drawing when the screen is locked or the display is off, and some tests then never finish.
export const screenLocked = () => /"CGSSessionScreenIsLocked"\s*=\s*Yes/.test(sh('ioreg', '-n', 'Root', '-d1'))
export const hardware = () => ({ model: sh('sysctl', '-n', 'hw.model'), cpu: cpus()[0].model, cores: cpus().length, ramGiB: totalmem() / 2 ** 30, darwin: release(), macos: sh('sw_vers', '-productVersion'), build: sh('sw_vers', '-buildVersion') })

// Memory as Activity Monitor shows it (physical footprint), summed over a set of processes, in MiB.
export function footprint(pids) {
  let mib = 0, n = 0
  for (const l of sh('top', '-l', '1', '-stats', 'pid,mem').split('\n')) {
    const m = l.match(/^\s*(\d+)\s+(\d+)([BKMG])/); if (!m || !pids.has(+m[1])) continue
    mib += +m[2] * { B: 1 / 2 ** 20, K: 1 / 1024, M: 1, G: 1024 }[m[3]]; n++
  }
  return { mib: Math.round(mib), processes: n }
}

// ---- browsers ------------------------------------------------------------------------------------
const plist = (app, key) => sh('defaults', 'read', join(app, 'Contents/Info'), key)
const CHROMIUM = { chrome: '/Applications/Google Chrome.app', brave: '/Applications/Brave Browser.app', edge: '/Applications/Microsoft Edge.app' }
// chrome, brave, edge, webkit, or NAME=/path/to/Some.app (or a plain executable) that accepts the arguments in README.md
export function browser(spec) {
  const [name, path] = spec.split(/=(.*)/s)
  if (!CHROMIUM[name]) { mkdirSync(WORK, { recursive: true }); execFileSync('cc', ['-O', join(HERE, 'macos/owner.c'), '-o', OWNER], { stdio: 'inherit' }) }
  if (path || CHROMIUM[name]) {
    const app = resolve(path || CHROMIUM[name]), bundle = app.endsWith('.app')
    if (!existsSync(app)) throw Error(`${name}: ${app} does not exist`)
    return { name, chromium: !path, exe: bundle ? join(app, 'Contents/MacOS', plist(app, 'CFBundleExecutable')) : app, version: bundle ? plist(app, 'CFBundleShortVersionString') : basename(app) }
  }
  if (name !== 'webkit') throw Error(`Unknown browser ${name}`)
  const app = join(WORK, 'SystemWebKit.app/Contents'), exe = join(app, 'MacOS/SystemWebKit')
  mkdirSync(join(app, 'MacOS'), { recursive: true })
  writeFileSync(join(app, 'Info.plist'), readFileSync(join(HERE, 'macos/Info.plist')))
  execFileSync('swiftc', ['-O', join(HERE, 'macos/main.swift'), '-o', exe], { stdio: 'inherit' })
  const safari = '/Applications/Safari.app'
  return { name, host: true, exe, version: `system WebKit, as in Safari ${plist(safari, 'CFBundleShortVersionString')} (${plist(safari, 'CFBundleVersion')})` }
}

// Starts a separate instance with a temporary profile. Only that process is ever signalled.
export async function launch(b, urls, { headed, appArgs, debug } = {}) {
  mkdirSync(WORK, { recursive: true })
  const profile = b.chromium && mkdtempSync(join(WORK, `profile-${b.name}-`))
  const args = b.chromium
    ? [`--user-data-dir=${profile}`, '--no-first-run', '--no-default-browser-check', '--use-mock-keychain', '--window-size=1440,900', '--window-position=10,10',
      ...(headed ? [] : ['--headless=new']), ...(debug || !headed ? ['--remote-debugging-port=0'] : []), ...urls]
    : [...(b.host ? ['--temporary-session', '--window-size=1440,900', ...(headed ? [] : ['--quiet-window'])] : appArgs), ...urls]
  for (const [signal, code] of [['SIGINT', 130], ['SIGTERM', 143]]) process.removeAllListeners(signal).once(signal, async () => { proc.removeAllListeners('exit'); await inst.close(); process.exit(code) }) // stopping the harness also closes its browser
  const t0 = now(), proc = b.chromium ? spawn(b.exe, args, { stdio: 'ignore' }) : spawn(OWNER, ['run', b.exe, ...args], { stdio: 'ignore' }), gone = () => proc.exitCode !== null || proc.signalCode
  const inst = { proc, pid: proc.pid, t0, gone, tree: () => tree(proc.pid, !b.chromium), async close() {
    if (!gone()) proc.kill('SIGTERM')
    for (let i = 0; i < 80 && !gone(); i++) await sleep(100)
    if (!gone()) proc.kill('SIGKILL')
    if (profile) for (let i = 0; i < 10; i++) try { rmSync(profile, { recursive: true, force: true }); break } catch { await sleep(200) }
  } }
  await new Promise((ok, no) => { proc.once('spawn', ok); proc.once('error', no) })
  if (!debug) return inst
  try {
    const portFile = join(profile, 'DevToolsActivePort'); let lines
    for (let i = 0; i < 3000 && !lines?.[1]; i++) { if (gone()) throw Error(`${b.name} exited`); await sleep(5); if (existsSync(portFile)) lines = readFileSync(portFile, 'utf8').split('\n') }
    inst.cdp = await CDP.open(`ws://127.0.0.1:${lines[0]}${lines[1]}`)
    return inst
  } catch (e) { await inst.close(); throw e }
}

// Chrome DevTools Protocol. Only used by `pageload`, to count requests and bytes.
export class CDP {
  static async open(url) { const c = new CDP(); c.ws = new WebSocket(url); c.id = 0; c.wait = new Map(); c.on = new Set()
    await new Promise((ok, no) => { c.ws.onopen = ok; c.ws.onerror = () => no(Error('CDP connect failed')) })
    c.ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { const w = c.wait.get(m.id); c.wait.delete(m.id); m.error ? w?.no(Error(m.error.message)) : w?.ok(m.result) } else for (const f of c.on) f(m) }
    c.ws.onclose = () => { c.closed = true; for (const w of c.wait.values()) w.no(Error('CDP closed')); c.wait.clear() }
    return c }
  send(method, params = {}, sessionId) { if (this.closed) return Promise.reject(Error('CDP closed')); const id = ++this.id; return new Promise((ok, no) => { this.wait.set(id, { ok, no }); this.ws.send(JSON.stringify({ id, method, params, sessionId })) }) }
  async page() { const { targetId } = await this.send('Target.createTarget', { url: 'about:blank' }), { sessionId } = await this.send('Target.attachToTarget', { targetId, flatten: true })
    const p = { sessionId, send: (m, a) => this.send(m, a, sessionId), eval: async expression => { const r = await p.send('Runtime.evaluate', { expression, returnByValue: true }); if (r.exceptionDetails) throw Error(r.exceptionDetails.text); return r.result.value },
      goto: async (url, timeout) => { let done; const loaded = new Promise(r => done = r), f = m => { if (m.sessionId === sessionId && m.method === 'Page.loadEventFired') done(true) }
        this.on.add(f); try { const r = await p.send('Page.navigate', { url }); if (r.errorText) throw Error(r.errorText); return await Promise.race([loaded, sleep(timeout, false)]) } finally { this.on.delete(f) } } }
    await p.send('Page.enable'); return p }
}

// ---- local server --------------------------------------------------------------------------------
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.woff2': 'font/woff2', '.webp': 'image/webp' }
// Every browser reports in the same way: the served page carries a small script that posts to /__bench.
// `routes` maps a path to a whole page. `inject` maps a path in the suite folder to a script added at its end.
export function serve(root) {
  root = resolve(root)
  const s = { routes: {}, inject: {}, run: 0, onReport: () => {} }
  const page = (res, html) => { res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' }); res.end(html) }
  const script = js => `<script>{const RUN=${s.run};let hidden=document.hidden;document.addEventListener('visibilitychange',()=>{hidden||=document.hidden});const report=o=>fetch('/__bench',{method:'POST',body:JSON.stringify({run:RUN,hidden,path:location.pathname,view:[innerWidth,innerHeight,devicePixelRatio],ua:navigator.userAgent,...o})});${js}}</script>`
  const server = createServer((req, res) => {
    const path = decodeURIComponent(req.url.split('?')[0])
    if (req.method === 'POST' && path === '/__bench') { let d = ''; req.on('data', x => d += x); req.on('end', () => { const at = now(); res.end(); try { const o = JSON.parse(d); if (o.run === s.run) s.onReport(o, at) } catch {} }); return }
    if (s.routes[path]) return page(res, s.routes[path] + script(`addEventListener('load',()=>setTimeout(()=>report({}),0))`))
    let f = normalize(join(root, path)); if (!f.startsWith(root)) { res.writeHead(403); return res.end() }
    try { if (statSync(f).isDirectory()) f = join(f, 'index.html')
      if (s.inject[path]) return page(res, readFileSync(f, 'utf8') + script(s.inject[path]))
      const { size } = statSync(f); res.writeHead(200, { 'content-type': TYPES[extname(f)] || 'application/octet-stream', 'content-length': size }); createReadStream(f).pipe(res)
    } catch { res.writeHead(404); res.end() }
  })
  return new Promise(r => server.listen(0, '127.0.0.1', () => r(Object.assign(s, { url: `http://127.0.0.1:${server.address().port}`, close: () => { server.closeAllConnections(); server.close() } }))))
}

export function save(file, data) { mkdirSync(join(HERE, 'results'), { recursive: true }); writeFileSync(join(HERE, 'results', file), JSON.stringify(data, null, 1) + '\n') }
