// node run.mjs <speedometer|jetstream|motionmark|startup|memory|pageload> [options]   See README.md
import { parseArgs } from 'node:util'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { HERE, WORK, browser, launch, power, screenLocked, meter, hardware, serve, summary, compare, random, shuffle, footprint, save, sleep, now, sh } from './lib.mjs'

const { values: o, positionals: [test] } = parseArgs({ allowPositionals: true, options: {
  browsers: { type: 'string', default: 'chrome,brave,webkit' }, runs: { type: 'string', default: '5' }, 'extra-rounds': { type: 'string', default: '0' }, headed: { type: 'boolean', default: false },
  'app-args': { type: 'string', default: '--temporary-session --window-size=1440,900' }, 'max-background': { type: 'string', default: '1' }, 'wait-quiet': { type: 'string', default: '0' }, rest: { type: 'string', default: '30' },
  seed: { type: 'string', default: String(Date.now() % 1e9) }, tabs: { type: 'string', default: '10' }, urls: { type: 'string', default: join(HERE, 'urls.txt') }, label: { type: 'string', default: '' }, quick: { type: 'boolean', default: false } } })
const Q = o.quick, N = +o.runs, TABS = +o.tabs, LIMIT = +o['max-background'] // --quick only proves that the harness works
const every = js => `const t=setInterval(async()=>{const r=(()=>{${js}})();if(r){clearInterval(t);report(r)}},2000);`
const SUITES = {
  speedometer: { dir: 'Speedometer', path: '/Speedometer/', query: '?startAutomatically' + (Q ? '&iterationCount=2' : ''), limit: 600,
    js: every(`const m=globalThis.benchmarkClient?.metrics;return m&&m.Score&&location.hash!=='#running'?{score:m.Score.mean,ci:m.Score.delta,values:m.Score.values}:null`) },
  jetstream: { dir: 'JetStream', path: '/JetStream/', query: Q ? '?test=richards,navier-stokes' : '', limit: 1200,
    js: `const w=setInterval(()=>{if(document.querySelector('#status a.button')){clearInterval(w);JetStream.start()}},500);` + every(`return globalThis.JetStream?.isDone?{score:parseFloat(document.querySelector('#result-summary .score')?.textContent.replace(/,/g,''))}:null`) },
  motionmark: { dir: 'MotionMark', path: '/MotionMark/MotionMark/', query: '', limit: 900,
    js: `const w=setInterval(()=>{const b=document.getElementById('start-button');if(b&&!b.disabled){clearInterval(w);benchmarkController.startBenchmark()}},500);` + every(`const e=document.querySelector('#results.selected .score');return e?.textContent?{score:parseFloat(e.textContent),text:e.textContent,frameRate:document.getElementById('frame-rate-label')?.textContent}:null`) },
}
const tabHtml = i => `<!doctype html><title>Tab ${i}</title><body>${Array.from({ length: 1500 }, (_, k) => `<div style="padding:4px;border:1px solid #ccc">Row ${k} of tab ${i} <button>b</button></div>`).join('')}<script>window.d=Array.from({length:2e5},(_,k)=>({k,s:'v'+k}))</script>`

// Opens the paths as tabs, waits for `count` different pages to report, then calls `then` while the browser is still open.
async function open(b, server, paths, limit, then = () => {}) {
  server.run++
  const seen = new Map(); let wake, last; const all = new Promise(r => wake = r)
  server.onReport = (r, at) => { if (!seen.has(r.path)) { seen.set(r.path, r); last = at; if (seen.size === paths.length) wake(true) } }
  const list = paths.map(p => server.url + p), split = b.chromium && !o.headed && list.length > 1 // headless Chrome accepts only one address at launch
  const stop = meter(), i = await launch(b, split ? list.slice(0, 1) : list, { headed: o.headed, debug: split, appArgs: o['app-args'].split(' ').filter(Boolean) })
  try {
    if (split) for (const url of list.slice(1)) await i.cdp.send('Target.createTarget', { url, background: true })
    const died = new Promise((_, no) => i.proc.once('exit', (c, s) => no(Error(`browser exited by itself after ${Math.round((now() - i.t0) / 1000)} s (${s || c})`))))
    if (!await Promise.race([all, died, sleep(limit * 1000, false)])) throw Error(`time limit: ${seen.size} of ${paths.length} pages reported`)
    const ms = last - i.t0, extra = await then(i), backgroundCores = stop(i.tree()), first = seen.values().next().value
    return { ...first, ms, ...extra, run: undefined, path: undefined, backgroundCores, hidden: seen.get(paths[0].split('?')[0]).hidden }
  } finally { i.proc.removeAllListeners('exit'); await i.close() }
}
const mem = settle => async i => { await sleep(settle); const f = footprint(i.tree()); return { mib: f.mib, processes: f.processes } }

const TESTS = {
  // Process start until the first local page has loaded, new profile.
  async startup(b, s) { const { ms, ...r } = await open(b, s, ['/ping'], 60); return { ...r, firstPageMs: Math.round(ms) } },
  // Activity Monitor memory with one tiny page, then in a new session with N tabs. Each browser treats background tabs as it does by default.
  async memory(b, s) {
    const one = await open(b, s, ['/ping'], 60, mem(Q ? 1000 : 10000)); await sleep(2000)
    const many = await open(b, s, Array.from({ length: TABS }, (_, k) => `/tab${k}`), 90, mem(Q ? 1000 : 20000))
    return { ...many, idleMiB: one.mib, tabsMiB: many.mib, tabs: TABS, mib: undefined, ms: undefined, backgroundCores: Math.max(one.backgroundCores, many.backgroundCores) }
  },
  // Real sites, Chrome and Brave only for now: requests and bytes come from the DevTools protocol. A new instance and an empty cache for every page.
  async pageload(b) {
    if (!b.chromium) throw Error('pageload supports only Chrome, Brave and Edge')
    const pages = [], stop = meter(); let spent = new Set()
    for (const url of urls) {
      const i = await launch(b, ['about:blank'], { headed: o.headed, debug: true }); let row = { url }
      try {
        await sleep(10000) // lets first-run downloads such as ad-block lists finish; headless Brave quits by itself 32 s after launch
        const p = await i.cdp.page(); await p.send('Network.enable'); let bytes = 0, requests = 0, blocked = 0, status = 0
        i.cdp.on.add(m => { if (m.sessionId !== p.sessionId) return; if (m.method === 'Network.requestWillBeSent') requests++; if (m.method === 'Network.loadingFinished') bytes += m.params.encodedDataLength
          if (m.method === 'Network.loadingFailed' && m.params.blockedReason) blocked++; if (m.method === 'Network.responseReceived' && m.params.type === 'Document' && !status) status = m.params.response.status })
        const ok = await p.goto(url, 12000); await sleep(3000)
        const t = await p.eval(`(()=>{const n=performance.getEntriesByType('navigation')[0];const c=performance.getEntriesByName('first-contentful-paint')[0];return {load:n.loadEventEnd,dcl:n.domContentLoadedEventEnd,ttfb:n.responseStart,fcp:c?.startTime}})()`)
        row = { url, ok: ok && status < 400, status, loadMs: t.load, dclMs: t.dcl, ttfbMs: t.ttfb, fcpMs: t.fcp, requests, blocked, kB: Math.round(bytes / 1000) }
      } catch (e) { row = { url, ok: false, error: e.message } } finally { spent = i.tree(); await i.close() }
      pages.push(row)
    }
    return { pages, backgroundCores: stop(spent) }
  },
}
const suiteRun = s => (b, server) => open(b, server, [s.path + s.query], s.limit)

const suite = SUITES[test], job = suite ? suiteRun(suite) : TESTS[test]
if (!job) { console.error(`Usage: node run.mjs <${[...Object.keys(SUITES), ...Object.keys(TESTS)].join('|')}> [options]. See README.md`); process.exit(2) }
const list = o.browsers.split(',').map(browser), rnd = random(+o.seed)
const urls = test === 'pageload' ? readFileSync(o.urls, 'utf8').split('\n').map(s => s.trim()).filter(s => s && !s.startsWith('#')) : []
const server = await serve(join(WORK, 'suites'))
server.routes['/ping'] = '<!doctype html><title>ping</title><p>ready'
for (let k = 0; k < TABS; k++) server.routes[`/tab${k}`] = tabHtml(k)
if (suite) server.inject[suite.path] = suite.js

const report = { test, label: Q ? 'QUICK HARNESS CHECK, NOT A RESULT' : o.label, mode: o.headed ? 'visible windows' : 'headless Chrome and Brave, click-through WebKit window', options: { runs: N, seed: +o.seed, restSeconds: +o.rest, maxBackgroundCores: LIMIT, ...(list.some(b => !b.chromium && !b.host) && { appArgs: o['app-args'] }) },
  suiteCommit: suite && sh('git', '-C', join(WORK, 'suites', suite.dir), 'rev-parse', 'HEAD'), hardware: hardware(), browsers: Object.fromEntries(list.map(b => [b.name, b.version])), runs: [] }
const file = `${new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19)}-${test}.json`
const idle = async () => { const stop = meter(); await sleep(3000); return stop() }
const good = name => report.runs.filter(r => r.browser === name && !r.error && !r.notValid.length).length
if (test === 'startup') for (const b of list) try { await job(b, server) } catch {} // one unrecorded start each, so that no browser pays for a cold disk cache

for (let r = 0; r < N + +o['extra-rounds'] && (r < N || list.some(b => good(b.name) < N)); r++) for (const b of shuffle(list, rnd)) {
  await sleep(+o.rest * 1000)
  let quietBefore = await idle()
  for (const t = now(); quietBefore > LIMIT && now() - t < +o['wait-quiet'] * 60000;) { await sleep(10000); quietBefore = await idle() }
  const before = power(), row = { browser: b.name, round: r, before: { ...before, backgroundCores: quietBefore } }
  try { if (screenLocked()) throw Error('not started: the screen is locked'); Object.assign(row, await job(b, server)) } catch (e) { row.error = e.message }
  const after = power(), busy = test === 'startup' ? quietBefore : row.backgroundCores // a start is too short to meter, so use the seconds just before it
  row.after = after
  row.notValid = [ // why this run may not be published. Decided without looking at the score.
    Q && 'quick check', !o.headed && 'no visible window', (before.power !== 'mains' || after.power !== 'mains') && 'on battery', (before.lowPowerMode || after.lowPowerMode) && 'low power mode',
    (before.thermalWarning || after.thermalWarning) && 'thermal warning', screenLocked() && 'screen was locked', row.hidden && 'window was covered or hidden', !row.error && !(busy <= LIMIT) && `other programs used ${busy} cores` ].filter(Boolean)
  report.runs.push(row); save(file, report)
  console.log(r, b.name, row.error || [row.score ?? row.firstPageMs ?? (row.pages ? `${row.pages.filter(p => p.ok).length} pages` : `${row.idleMiB} / ${row.tabsMiB} MiB`), row.text, row.view?.join('x')].filter(Boolean).join(' '), `| background ${quietBefore} -> ${row.backgroundCores} | battery ${after.batteryPct}% |`, row.notValid.join('; ') || 'valid')
}
server.close()

const keys = { startup: ['firstPageMs'], memory: ['idleMiB', 'tabsMiB'] }[test] || ['score'], final = list.every(b => good(b.name) >= N) && N >= 5
const rows = name => report.runs.filter(r => r.browser === name && !r.error && (!final || !r.notValid.length))
report.status = final ? 'FINAL: every browser has enough valid runs. Only valid runs are summarised.' : 'PROVISIONAL: do not publish as a result. All completed runs are summarised.'
report.summary = Object.fromEntries(list.map(b => [b.name, test === 'pageload'
  ? Object.fromEntries(urls.map((u, n) => { const g = rows(b.name).map(r => r.pages[n]).filter(p => p?.ok); return [u, Object.fromEntries([['ok', g.length], ...['loadMs', 'fcpMs', 'kB', 'requests', 'blocked'].map(k => [k, summary(g.map(p => p[k]))])])] }))
  : { ...Object.fromEntries(keys.map(k => [k, summary(rows(b.name).map(r => r[k]))])), valid: good(b.name), failed: report.runs.filter(r => r.browser === b.name && r.error).length }]))
if (test !== 'pageload') { report.comparisons = {}; for (const a of list) for (const b of list) if (a !== b) for (const k of keys) report.comparisons[`${a.name} against ${b.name}, ${k}`] = compare(report.summary[a.name][k], report.summary[b.name][k], !!suite) }
save(file, report)
console.log(report.status); console.log(JSON.stringify({ ...report.summary, ...report.comparisons }, null, 1)); console.log(`results/${file}`)
process.exit(0)
