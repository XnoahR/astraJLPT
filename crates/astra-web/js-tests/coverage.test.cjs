// Every piece of UI text in the real astraJLPT reader HTML must have an
// Indonesian translation, so new reader UI cannot silently stay English.
// Skipped when the astraJLPT-Editorial checkout is not next to AstraRust
// (override with ASTRA_EDITORIAL_ROOT).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const engine = require('../assets/i18n.js');
const dict = engine.compile(JSON.parse(fs.readFileSync(path.join(__dirname, '../i18n/reader.id.json'), 'utf8')));

const root = path.resolve(process.env.ASTRA_EDITORIAL_ROOT || path.join(__dirname, '../../../../astraJLPT-Editorial'), 'astraJLPT');

/** Text that is intentionally the same in both languages. */
const KEEP = new Set([
  'astra', 'JLPT', 'astraJLPT', 'PDF ↗', 'timer', 'browser', 'sub', 'text', 'paper', 'rubi', 'neon', 'margin',
  'reset timer', 'Reset timer', 'Workbook', 'Vol. 2', 'Editorial', 'auto-spoil', 'spoil', 'reset', 'Principal',
]);
/** Editorial content and identifiers that happen to sit outside the paper body. */
const CONTENT = [
  /^Partial (practice|source coverage)/, /^%rubi: /, /^rubi: \d+$/, /@/, /^additional-assets\//, /\.(pdf|xlsx)$/i,
  /^[A-Z0-9][A-Z0-9._\-/]*$/, /^N\d(_\w+)+$/,
];

const VOID = new Set(['meta', 'link', 'br', 'img', 'input', 'source', 'hr', 'col', 'wbr', 'area', 'base', 'param', 'track', 'embed']);
const RAW = new Set(['script', 'style']);
const ATTRS = ['title', 'aria-label', 'placeholder', 'alt', 'aria-valuetext'];

function decode(s) {
  return s.replace(/&(#x[0-9a-f]+|#\d+|amp|lt|gt|quot|apos|nbsp);/gi, (m, e) => {
    const l = e.toLowerCase();
    if (l === 'amp') return '&'; if (l === 'lt') return '<'; if (l === 'gt') return '>';
    if (l === 'quot') return '"'; if (l === 'apos') return "'"; if (l === 'nbsp') return ' ';
    return String.fromCodePoint(l[1] === 'x' ? parseInt(l.slice(2), 16) : parseInt(l.slice(1), 10));
  });
}

function attrsOf(src) {
  const out = {};
  for (const m of src.matchAll(/([\w:-]+)(?:\s*=\s*("[^"]*"|'[^']*'|[^\s"'>]+))?/g)) {
    let v = m[2] ?? '';
    if (v[0] === '"' || v[0] === "'") v = v.slice(1, -1);
    out[m[1].toLowerCase()] = decode(v);
  }
  return out;
}

/** UI strings (outside `.paper`, palettes and scripts; outside <main> on review pages). */
function uiStrings(html, isReview) {
  const found = [];
  const stack = [];
  const ctx = () => ({ skip: stack.some((f) => f.skip), paper: stack.some((f) => f.paper), main: stack.some((f) => f.main) });
  const take = (s) => {
    const c = ctx();
    if (c.skip || c.paper || (isReview && c.main)) return;
    const norm = s.replace(/\s+/g, ' ').trim();
    if (/[A-Za-z]{2}/.test(norm) && !/[぀-ヿ㐀-鿿＀-￯]/.test(norm)) found.push(norm);
  };
  const re = /<!--[\s\S]*?-->|<![^>]*>|<(\/?)([a-zA-Z][\w-]*)((?:[^>"']|"[^"]*"|'[^']*')*)>|([^<]+)/g;
  let m;
  while ((m = re.exec(html))) {
    if (m[4] !== undefined) { take(decode(m[4])); continue; }
    if (!m[2]) continue;
    const tag = m[2].toLowerCase();
    if (m[1]) {
      const i = stack.map((f) => f.tag).lastIndexOf(tag);
      if (i >= 0) stack.length = i;
      continue;
    }
    if (RAW.has(tag)) {
      const end = html.indexOf('</' + tag, re.lastIndex);
      re.lastIndex = end < 0 ? html.length : end;
      continue;
    }
    const a = attrsOf(m[3]);
    const cls = (a.class || '').split(/\s+/);
    const frame = {
      tag,
      skip: a.translate === 'no' || cls.includes('theme-card') || cls.includes('theme-catalog') || a.id === 'quick-picks' || tag === 'svg',
      paper: cls.includes('paper'),
      main: tag === 'main',
    };
    if (!frame.skip) {
      const before = stack.length;
      stack.push(frame);
      for (const name of ATTRS) if (a[name]) take(a[name]);
      if (tag === 'input' && ['button', 'submit', 'reset'].includes(a.type) && a.value) take(a.value);
      stack.length = before;
    }
    if (!VOID.has(tag) && !m[3].trim().endsWith('/')) stack.push(frame);
  }
  return found;
}

function* htmlFiles(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) yield* htmlFiles(full);
    else if (entry.name.endsWith('.html')) yield full;
  }
}

test('reader UI text has Indonesian translations', { skip: !fs.existsSync(root) && `no reader at ${root}` }, () => {
  const missing = new Map();
  let checked = 0;
  for (const file of htmlFiles(root)) {
    const isReview = path.basename(path.dirname(file)) === 'reviews';
    for (const s of uiStrings(fs.readFileSync(file, 'utf8'), isReview)) {
      checked++;
      if (KEEP.has(s) || CONTENT.some((rx) => rx.test(s))) continue;
      if (engine.translate(dict, s) !== null) continue;
      if (!missing.has(s)) missing.set(s, path.relative(root, file));
    }
  }
  const list = [...missing].map(([s, f]) => `  ${JSON.stringify(s)}  (${f})`).join('\n');
  assert.equal(missing.size, 0, `${missing.size} untranslated UI strings (of ${checked} checked):\n${list}`);
});
