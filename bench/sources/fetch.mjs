// Re-derives the "sourced" numbers in docs/research/02-benchmarks.md from public raw data.
// node sources/fetch.mjs [mozilla|wpt|interop|privacy|leaderboard]   (default: all). Read-only network requests, nothing about the user is sent.
import { gunzipSync } from 'node:zlib'
import { median } from '../lib.mjs'
const get = async (u, as = 'json') => { const r = await fetch(u, { signal: AbortSignal.timeout(120000) }); if (!r.ok) throw Error(`${r.status} ${u}`); return as === 'json' ? r.json() : as === 'text' ? r.text() : Buffer.from(await r.arrayBuffer()) }
const f = (x, d = 2) => x.toFixed(d)

const jobs = {
  // Mozilla runs the same suites on Chrome, Firefox and Safari in its Mac lab. Median of the last 14 days.
  async mozilla() {
    const all = Object.values(await get('https://treeherder.mozilla.org/api/project/mozilla-central/performance/signatures/?framework=13&interval=2592000&subtests=0'))
    const want = new Set(['speedometer3', 'jetstream3', 'motionmark-1-3', 'motionmark-htmlsuite-1-3'])
    for (const s of all.filter(s => want.has(s.suite) && /mac.*aarch64-shippable/.test(s.machine_platform) && !s.parent_signature && !s.extra_options?.includes('samply-profile')).sort((a, b) => a.suite.localeCompare(b.suite))) {
      const r = await get(`https://treeherder.mozilla.org/api/performance/summary/?repository=mozilla-central&signature=${s.id}&framework=13&interval=2592000&all_data=true`)
      const d = r.flatMap(x => x.data || []).sort((a, b) => a.push_timestamp < b.push_timestamp ? -1 : 1); if (!d.length) continue
      const last = new Date(d.at(-1).push_timestamp + 'Z'), v = d.filter(p => last - new Date(p.push_timestamp + 'Z') <= 14 * 864e5).map(p => p.value)
      console.log(s.suite.padEnd(25), (s.application || '').padEnd(11), s.machine_platform, 'median', f(median(v)), `range ${f(Math.min(...v))}-${f(Math.max(...v))} n=${v.length} last ${last.toISOString().slice(0, 10)}`)
    }
  },
  // Latest full Web Platform Tests runs. Raw pass share is dominated by huge generated tests, so the per-file mean is fairer.
  async wpt() {
    const runs = []
    for (const q of ['product=chrome&label=stable&label=master', 'product=edge&label=stable&label=master', 'product=firefox&label=stable&label=master', 'product=safari&label=stable&label=master', 'product=servo', 'product=ladybird']) runs.push(...await get(`https://wpt.fyi/api/runs?max-count=1&${q}`))
    const data = []
    for (const r of runs) { const b = await get(r.results_url, 'buffer'); data.push([r, JSON.parse(b[0] === 0x1f ? gunzipSync(b) : b)]) }
    const common = Object.keys(data[0][1]).filter(k => data.every(([, d]) => k in d))
    for (const [r, d] of data) { let p = 0, t = 0; for (const v of Object.values(d)) { p += v.c[0]; t += v.c[1] }
      const mean = common.reduce((s, k) => { const { c: [a, b], s: st } = d[k]; return s + (b ? a / b : +(st === 'P' || st === 'O')) }, 0) / common.length
      console.log(r.browser_name.padEnd(9), r.browser_version.padEnd(26), r.os_name, r.time_start.slice(0, 10), `subtests passed ${f(100 * p / t)}%`, `per-file mean ${f(100 * mean)}% over ${common.length} shared files`) }
  },
  async interop() {
    for (const ch of ['stable', 'experimental']) {
      const [h, ...rows] = (await get(`https://raw.githubusercontent.com/web-platform-tests/results-analysis/gh-pages/data/interop-2026/interop-2026-${ch}-v2.csv`, 'text')).trim().split('\n').map(l => l.split(','))
      const l = rows.at(-1), by = {}; h.forEach((k, i) => { const m = k.match(/^(chrome|edge|firefox|safari|interop)-interop-2026-/); if (m && l[i] !== '' && l[i] !== '-') (by[m[1]] ||= []).push(+l[i]) })
      console.log('Interop 2026', ch, l[0], Object.entries(by).map(([k, v]) => `${k} ${f(v.reduce((a, b) => a + b) / v.length / 10, 1)}`).join(', '), '(plain mean of 20 focus areas)')
    }
  },
  // Counts the pass and fail marks in the desktop table on privacytests.org. "No such feature" cells are not counted either way.
  async privacy() {
    const html = await get('https://privacytests.org/', 'text'), rows = html.split(/<tr[ >]/).slice(1)
    const names = [...rows[0].matchAll(/alt="([a-z]+) logo"/g)].map(m => m[1]), n = names.map(() => ({ pass: 0, fail: 0, fingerprint: 0, groups: {} })); let group = ''
    for (const r of rows.slice(1)) { const h = r.match(/subheading-title">([^<]+)/); if (h) { group = h[1]; continue }
      r.split(/<td[ >]/).slice(2).forEach((c, i) => { const k = c.match(/class="dataPoint ([a-z]+)/)?.[1]; if (!n[i] || !['good', 'bad'].includes(k)) return
        const g = n[i].groups[group] ||= [0, 0]; g[1]++; if (k === 'good') { n[i].pass++; g[0]++; if (/fingerprint/i.test(group)) n[i].fingerprint++ } else n[i].fail++ }) }
    console.log(html.match(/Updated [\d-]+/)?.[0]); names.map((b, i) => [b, n[i]]).sort((a, b) => b[1].pass - a[1].pass).forEach(([b, v]) => console.log(b.padEnd(11), 'pass', v.pass, 'fail', v.fail, 'fingerprinting', `${v.fingerprint}/24`))
    for (const b of ['safari', 'brave']) console.log(b, JSON.stringify(n[names.indexOf(b)].groups))
  },
  // Scores of the third-party automation leaderboard, recomputed from its published results, and what a new entrant needs.
  async leaderboard() {
    const rows = await get('https://raw.githubusercontent.com/Atharvsinh-codez/browser-benchmark/main/results.json')
    const score = (x, field) => x.coverage + 25 * x.rate4 / Math.max(...field.map(r => r.rate4)) + 15 * Math.min(...field.map(r => r.memory)) / x.memory
    for (const r of rows) console.log(r.name.padEnd(15), 'recomputed', f(score(r, rows)), 'published', f(r.score))
    const lead = rows.find(r => r.key === 'blood')
    console.log('\nNew entrant with all checks passed (60/60). Pages/s needed to finish above Blood Browser once the field is rescored:')
    for (const memory of [30, 40, 50, 60, 66.4, 75, 80, 90, 98, 120, 150, 200, 300, 350, 450]) for (let rate4 = 0.1; ; rate4 += 0.1) { const me = { coverage: 60, memory, rate4 }, field = [...rows, me]; if (score(me, field) > score(lead, field)) { console.log(`${String(memory).padStart(6)} MiB  > ${f(rate4, 1)} pages/s   (own score ${f(score(me, field))}, Blood ${f(score(lead, field))})`); break } }
    console.log('\nField without Lightpanda:', rows.filter(r => r.key !== 'panda').map((r, _, a) => `${r.name} ${f(score(r, a))}`).slice(0, 3).join(', '))
  },
}
for (const j of process.argv.length > 2 ? process.argv.slice(2) : Object.keys(jobs)) { console.log(`\n== ${j}, fetched ${new Date().toISOString()}`); await jobs[j]() }
