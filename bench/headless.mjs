// Reads pages without a window: process start until the last answer. See README.md
//   node headless.mjs queen="/path/to/Queen Browser.app" [runs] [pages] [at once]
import { spawn } from 'node:child_process'
import { browser, launch, serve, summary, compare, random, shuffle, hardware, power, meter, save, sleep, now, HERE } from './lib.mjs'

const [ours, runs = 5, pages = 100, atOnce = 4] = process.argv.slice(2)
const READ = 'document.body.innerText', seed = Date.now() % 1e9, rnd = random(seed), s = await serve(HERE)
// A script in the page writes 200 rows, so a tool that does not run scripts reads nothing.
const answer = i => Array.from({ length: 200 }, (_, k) => `row ${k} of page ${i}: ${k * i}`).join('\n')
for (let i = 1; i <= pages; i++) s.routes[`/p${i}`] = `<!doctype html><title>${i}</title><body><script>for(let k=0;k<200;k++){const d=document.createElement('div');d.textContent=\`row \${k} of page ${i}: \${k*${i}}\`;document.body.append(d)}</script>`

async function chromium(b, urls) { // The usual way: a few tabs that go from page to page
  const i = await launch(b, ['about:blank'], { debug: true }), queue = urls.entries(), out = []
  try {
    await Promise.all(Array.from({ length: Math.min(atOnce, urls.length) }, async () => { const tab = await i.cdp.page(); for (const [k, url] of queue) { await tab.goto(url, 30000); out[k] = await tab.eval(READ) } }))
    return { ms: now() - i.t0, out }
  } finally { await i.close() }
}
async function queen(b, urls) {
  const t0 = now(), p = spawn(b.exe, ['--headless', `--at-once=${atOnce}`, `--script=return ${READ}`, ...urls]); let text = ''
  p.stdout.on('data', d => text += d); await new Promise(r => p.once('close', r))
  const ms = now() - t0, got = new Map(text.trim().split('\n').map(l => JSON.parse(l)).map(l => [l.address, l.result])); return { ms, out: urls.map(u => got.get(u)) }
}
const list = ['chrome', 'brave', ours].map(browser), rows = []
for (let run = 0; run < runs; run++) for (const count of [1, +pages]) for (const b of shuffle(list, rnd)) {
  await sleep(3000)
  const urls = Array.from({ length: count }, (_, k) => `${s.url}/p${k + 1}`), stop = meter(), { ms, out } = await (b.chromium ? chromium : queen)(b, urls)
  const row = { browser: b.name, count, ms: Math.round(ms), correct: out.filter((t, k) => t?.trim() === answer(k + 1)).length, otherCoresInclHelpers: stop(new Set()), ...power() }
  rows.push(row); console.log(row.browser, count, 'pages', row.ms, 'ms', row.correct, 'correct')
}
s.close()
const result = {}
for (const count of [1, +pages]) { const of = n => summary(rows.filter(r => r.browser === n && r.count === count && r.correct === count).map(r => r.ms)); const q = of(list[2].name)
  result[count] = Object.fromEntries(list.map(b => [b.name, { ...of(b.name), ...(b.chromium && { ours: compare(q, of(b.name), false) }) }])) }
console.log(JSON.stringify(result, null, 1))
save(`${new Date().toISOString().slice(0, 19).replaceAll(':', '-')}-headless.json`, { test: 'headless', unit: 'ms', seed, pages: +pages, atOnce: +atOnce, hardware: hardware(), browsers: list.map(({ name, version }) => ({ name, version })), result, rows })
