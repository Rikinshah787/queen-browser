// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Draws the results chart from the raw data. Our own browser makes the picture.
//   node chart.mjs "/path/to/Queen Browser.app" OUT_FOLDER results/A.json results/B.json ...
// It takes only files with the status FINAL.
import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';

const [app, out, ...files] = process.argv.slice(2);
const names = { queen: 'Queen', webkit: 'System WebKit', brave: 'Brave', chrome: 'Chrome' };
const panels = {
  startup: { firstPageMs: ['Start and show a page', 'ms', 'lower'] },
  memory: { idleMiB: ['Memory with one page', 'MiB', 'lower'], tabsMiB: ['Memory with ten tabs', 'MiB', 'lower'] },
  speedometer: { score: ['Speedometer 3.1: web apps', 'points', 'higher'] },
  jetstream: { score: ['JetStream 3.0: heavy scripts', 'points', 'higher'] },
  headless: { 1: ['Read 1 page', 'ms without a window', 'lower'], 100: ['Read 100 pages', 'ms without a window', 'lower'] },
};
const trial = process.env.TRIAL === 'yes';
const html = (text) => String(text).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
const number = (value) => (value >= 1000 ? Math.round(value).toLocaleString('en-US') : value >= 100 ? Math.round(value) : +value.toFixed(1));

let where;
const versions = { queen: new Set(), chrome: new Set(), brave: new Set() };
const drawn = files.flatMap((file) => {
  const data = JSON.parse(readFileSync(file));
  if (!data.status.startsWith('FINAL') && !trial) throw new Error(`${file} is not final`);
  where = `${data.hardware.cpu}, ${data.hardware.ramGiB} GB, macOS ${data.hardware.macos}`;
  const browsers = Array.isArray(data.browsers) ? data.browsers.map((b) => [b.name, b.version]) : Object.entries(data.browsers);
  for (const [name, version] of browsers) versions[name]?.add(name === 'queen' ? version : version.split('.')[0]);
  return Object.entries(panels[data.test]).map(([metric, [title, unit, better]]) => {
    const of = (name) => (data.test === 'headless' ? data.result[metric][name] : data.summary[name]?.[metric]);
    const rows = Object.keys(names).filter(of).map((name) => ({ name, ...of(name) }));
    const best = (a, b) => (better === 'lower' ? a.median - b.median : b.median - a.median);
    const queen = of('queen');
    // The same rule as in the harness: a gap that is not larger than the spread is a tie.
    const against = (other) => {
      const gap = Math.abs(queen.median - other.median);
      if (gap <= Math.max(queen.max - queen.min, other.max - other.min)) return 'tie';
      return best(queen, other) < 0 ? 'win' : 'loss';
    };
    const list = (result) => rows.filter((row) => row.name !== 'queen' && against(row) === result).map((row) => names[row.name]);
    const words = [['Queen beats', 'win'], ['Tie with', 'tie'], ['Loses to', 'loss']]
      .map(([text, result]) => [text, list(result)]).filter(([, who]) => who.length)
      .map(([text, who]) => `${text} ${new Intl.ListFormat('en').format(who)}`).join('. ');
    return { title, unit, better, words, rows: rows.sort(best) };
  });
});

const panel = ({ title, unit, better, words, rows }) => {
  const most = Math.max(...rows.map((row) => row.max));
  const at = (value) => `${(100 * value) / most}%`;
  const line = (row) => `<div class="row ${row.name}"><span>${names[row.name]}</span><div class="track">
    <i style="width:${at(row.median)}"></i><s style="left:${at(row.min)};width:${at(row.max - row.min)}"></s></div><b>${number(row.median)}</b></div>`;
  return `<section><h2>${html(title)}</h2><p>${unit}, ${better} is better</p>${rows.map(line).join('')}<footer>${html(words)}.</footer></section>`;
};
const runs = Math.min(...drawn.flatMap(({ rows }) => rows.map((row) => row.n)));
// Three panels in a row, and the last place is for the note.
const [width, height] = [1600, 240 + 420 * Math.ceil((drawn.length + 1) / 3)];
const note = `<section class="note"><h2>How we measured</h2><p>Middle value of at least ${runs} valid runs, in random order. The thin line goes from the lowest to the highest run. A gap that is not larger than this spread is a tie.</p>
  <p>${html(where)}. ${Object.entries(versions).map(([name, all]) => html(`${names[name]} ${[...all].sort().join(' and ')}`)).join(', ')}. Measured by us, not yet repeated by anyone else.</p><p>Script and raw data:<br>github.com/Rikinshah787/queen-browser</p></section>`;
const page = `<!doctype html><meta charset="utf-8"><title>Results</title><style>
  * { box-sizing: border-box; margin: 0 }
  body { width: ${width}px; height: ${height}px; padding: 64px 72px; background: #f4f5f3; color: #14181f; font: 24px/1.35 system-ui; display: flex; flex-direction: column }
  h1 { font: 600 68px/1.08 ui-serif, Georgia; letter-spacing: -.015em; margin-bottom: 52px }
  main { flex: 1; display: grid; grid-template-columns: repeat(3, 1fr); gap: 48px 56px; align-content: space-between }
  section { border-top: 2px solid #14181f; padding-top: 14px }
  h2 { font-size: 29px; line-height: 1.2 } section p { color: #4a525e; font-size: 21px; margin: 4px 0 20px }
  .note p { font-size: 23px; margin: 10px 0 0 }
  .row { display: grid; grid-template-columns: 6.6em 1fr 2.9em; align-items: center; gap: 12px; height: 48px; font-size: 22px; white-space: nowrap }
  .row b { font-variant-numeric: tabular-nums; text-align: right; font-weight: 500 }
  .track { position: relative; height: 24px } i { display: block; height: 24px; background: #7f8a99; border-radius: 0 4px 4px 0 }
  s { position: absolute; top: 11px; height: 2px; background: #14181f }
  .queen { font-weight: 700 } .queen b { font-weight: 700 } .queen i { background: #b81d27 }
  footer { font-size: 23px; margin-top: 14px; text-wrap: balance }
</style><h1>${trial ? 'TEST, NOT A RESULT' : html(process.env.TITLE || 'Where Queen wins, and where it loses')}</h1>
<main>${drawn.map(panel).join('')}${note}</main>`;

const server = createServer((_, reply) => reply.end(page)).listen(0, '127.0.0.1', () => {
  const args = ['--headless', `--window-size=${width},${height}`, `--pictures=${out}`, `http://127.0.0.1:${server.address().port}/`];
  execFile(`${app}/Contents/MacOS/queen-browser`, args, (error, text) => {
    server.close();
    console.log(error ? String(error) : text.slice(0, 200));
  });
});
