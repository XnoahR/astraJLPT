// Tests for assets/i18n.js and i18n/reader.id.json.
// Run: node --test crates/astra-web/js-tests/   (also run by `cargo test -p astra-web`)
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const engine = require('../assets/i18n.js');
const dict = engine.compile(JSON.parse(fs.readFileSync(path.join(__dirname, '../i18n/reader.id.json'), 'utf8')));
const tr = (s, paper = false) => engine.translate(dict, s, paper);

test('exact, whitespace and paper whitelist', () => {
  assert.equal(tr('Grade now'), 'Nilai sekarang');
  assert.equal(tr('  Clear answers\n'), '  Hapus jawaban\n');
  assert.equal(tr('Correct', true), 'Benar');
  assert.equal(tr('Grade now', true), null, 'non-whitelisted UI text is not touched inside .paper');
  assert.equal(tr('CD', true), null);
  assert.equal(tr('楽しかった'), null);
  assert.equal(tr('Something unknown'), null);
});

test('patterns translate their captured groups', () => {
  assert.equal(tr('N1 · July 2010 · astraJLPT'), 'N1 · Juli 2010 · astraJLPT');
  assert.equal(tr('N1 December 2023 PDF cover'), 'Sampul PDF N1 Desember 2023');
  assert.equal(tr('N4 · 2018 · Official Practice Workbook Vol. 2 · astraJLPT'), 'N4 · 2018 · Workbook Latihan Resmi Vol. 2 · astraJLPT');
  assert.equal(tr('70 questions · Vocabulary, Grammar, Reading'), '70 soal · Kosakata, Tata bahasa, Membaca');
  assert.equal(tr('Uncertainty index: 500'), 'Indeks ketidakpastian: 500');
  assert.equal(tr('Choose N5'), 'Pilih N5');
  assert.equal(tr('N5 hanafuda'), 'Hanafuda N5');
});

test('runtime messages built by app.js', () => {
  const cases = {
    'First try 3/5': 'Coba pertama 3/5',
    'Answered 12/35': 'Dijawab 12/35',
    '12 / 35 correct · First try 3/5': '12 / 35 benar · Coba pertama 3/5',
    '? / 35 grade hidden · Answered 4/35': '? / 35 nilai disembunyikan · Dijawab 4/35',
    'Time remaining: 1:49:59 (paused)': 'Sisa waktu: 1:49:59 (dijeda)',
    'Elapsed time: 0:00:05': 'Waktu berjalan: 0:00:05',
    'Written subtotal: 87 / 120': 'Subtotal tertulis: 87 / 120',
    'Warning: 3 unanswered questions. The timer is paused.': 'Peringatan: 3 soal belum dijawab. Timer sedang dijeda.',
    'Auto, 112% of screen layout, fit to screen width': 'Otomatis, 112% dari tata letak layar, sesuai lebar layar',
    'auto · A4 · ': 'otomatis · A4 · ',
    '1 question is excluded because the answer key is unconfirmed. This paper is partial; available questions are scored as a practice estimate.':
      '1 soal tidak dihitung karena kunci jawabannya belum terkonfirmasi. Paper ini tidak lengkap; soal yang tersedia dinilai sebagai perkiraan latihan.',
    'serika_dark · 2 custom settings': 'serika_dark · 2 pengaturan kustom',
    'Enter hours:minutes:seconds with a time limit greater than zero.': 'Masukkan jam:menit:detik dengan batas waktu lebih dari nol.',
    'Reset cell fill opacity': 'Reset opasitas isian sel',
    'wordmark · JLPT swatch': 'contoh warna logo · JLPT',
    'reading text hex': 'hex teks bacaan',
    'auto ·': 'otomatis ·',
  };
  for (const [en, id] of Object.entries(cases)) assert.equal(tr(en), id, en);
  assert.equal(tr('Incorrect. The correct answer is 3.', true), 'Salah. Jawaban yang benar adalah 3.');
  assert.equal(tr('Answer selected. Options 2 and 4 are marked.', true), 'Jawaban dipilih. Pilihan 2 dan 4 ditandai.');
});

test('every translation is a non-empty string and patterns compile', () => {
  const raw = JSON.parse(fs.readFileSync(path.join(__dirname, '../i18n/reader.id.json'), 'utf8'));
  for (const [k, v] of Object.entries(raw.exact)) assert.ok(typeof v === 'string' && v.length, k);
  for (const k of raw.paper) assert.ok(Object.hasOwn(raw.exact, k) || k === 'Cases & principal differences →', 'paper key has a translation: ' + k);
  assert.ok(dict.patterns.length > 10);
});
