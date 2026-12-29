// Reads pages without a window: process start until the last answer. See README.md
//   node headless.mjs queen="/path/to/Queen Browser.app" [runs] [pages] [at once]
import { spawn } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { browser, launch, serve, summary, compare, random, shuffle, hardware, power, meter, save, sleep, now, HERE, WORK } from './lib.mjs'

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
const output = async (b, args) => { const t0 = now(), p = spawn(b.exe, args, { stdio: ['ignore', 'pipe', 'ignore'] }); let text = ''; p.stdout.on('data', d => text += d); await new Promise(r => p.once('close', r)); return { ms: now() - t0, text } }
async function dump(b, urls) { // What Chrome itself offers for one page. Brave ended after 32 seconds without an answer
  const profile = mkdtempSync(join(WORK, 'profile-dump-')), { ms, text } = await output(b, ['--headless', `--user-data-dir=${profile}`, '--no-first-run', '--use-mock-keychain', '--dump-dom', ...urls])
  rmSync(profile, { recursive: true, force: true, maxRetries: 9, retryDelay: 200 })
  return { ms, out: [text.replace(/<(script|title)>.*?<\/\1>/gs, '').replace(/<\/div>/g, '\n').replace(/<[^>]*>/g, '')] }
}
async function queen(b, urls) {
  const { ms, text } = await output(b, ['--headless', `--at-once=${atOnce}`, `--script=return ${READ}`, ...urls])
  const got = new Map(text.trim().split('\n').map(l => JSON.parse(l)).map(l => [l.address, l.result])); return { ms, out: urls.map(u => got.get(u)) }
}
const list = ['chrome', 'brave', ours].map(browser), counts = [1, +pages], rows = [], result = {}
const entrants = count => list.flatMap(b => !b.chromium ? [[b.name, b, queen]] : [[b.name, b, chromium], ...(count === 1 && b.name === 'chrome' ? [[`${b.name} --dump-dom`, b, dump]] : [])])
for (let run = 0; run < runs; run++) for (const count of counts) for (const [name, b, read] of shuffle(entrants(count), rnd)) {
  const stop = meter(); await sleep(3000)
  const background = stop(), urls = Array.from({ length: count }, (_, k) => `${s.url}/p${k + 1}`), { ms, out } = await read(b, urls), state = power()
  const correct = out.filter((t, k) => t?.trim() === answer(k + 1)).length, valid = correct === count && background <= 1 && state.power === 'mains' && !state.lowPowerMode && !state.thermalWarning // the same rules as run.mjs
  rows.push({ name, count, ms: Math.round(ms), correct, valid, backgroundCoresBefore: background, ...state }); console.log(name, count, 'pages', Math.round(ms), 'ms', correct, 'correct', valid ? 'valid' : `NOT VALID, background ${background}`)
}
s.close()
const valid = (name, count) => rows.filter(r => r.valid && r.name === name && r.count === count).map(r => r.ms), queenName = list[2].name
for (const count of counts) result[count] = Object.fromEntries(entrants(count).map(([name]) => [name, { ...summary(valid(name, count)), ...(name !== queenName && { ours: compare(summary(valid(queenName, count)), summary(valid(name, count)), false) }) }]))
const status = counts.every(count => entrants(count).every(([name]) => valid(name, count).length >= 5)) ? 'FINAL' : 'PROVISIONAL: do not publish as a result'
console.log(JSON.stringify(result, null, 1), status)
save(`${new Date().toISOString().slice(0, 19).replaceAll(':', '-')}-headless.json`, { test: 'headless', unit: 'ms from process start to the last answer', status, seed, atOnce: +atOnce, hardware: hardware(), browsers: list.map(({ name, version }) => ({ name, version })), result, rows })
