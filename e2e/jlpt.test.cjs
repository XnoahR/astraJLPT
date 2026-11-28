// Fase 4: JLPT mode from the imported question bank. Needs the bank in the
// test database (run.sh imports it when the LyraPhi export is available).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, launch, device, login } = require('./lib.cjs');

test('JLPT mode: start, answer, resume, submit, review', async (t) => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'jlpt', errors);
    await login(page, 'e2e-jlpt-' + Date.now(), '/jlpt');
    const levels = await page.locator('select[name=level] option').allInnerTexts();
    if (levels.every((l) => /\(0 /.test(l))) {
      t.skip('question bank not imported');
      return;
    }
    await page.selectOption('select[name=level]', 'N4');
    await page.check('input[name=template][value=quick]');
    assert.equal(await page.inputValue('#jlpt-minutes'), '35', 'suggested time follows the exam type');
    await page.fill('#jlpt-minutes', '20');
    await page.click('#jlpt-start button.astra-btn.primary');
    await page.waitForURL(/\/jlpt\/s\/\d+/);

    // (the reader's settings panel has sample answer markings; only the paper matters)
    const paperHtml = await page.locator('.paper').evaluate((p) => p.outerHTML);
    assert.ok(!/data-correct|data-key=/.test(paperHtml), 'no answer keys before submitting');
    assert.equal(await page.locator('#settings').count(), 1, 'the reader settings panel is on the page');
    const total = await page.locator('article.question').count();
    assert.ok(total >= 30, 'about 30 questions');
    assert.match(await page.locator('#exam-timer').innerText(), /^0:(19|20):\d\d$/);
    assert.deepEqual(await page.locator('.astra-section-title').allInnerTexts(), ['言語知識（文字・語彙・文法）', '読解', '聴解']);
    assert.equal(await page.locator('img.astra-figure[src*="_q"][src$=".gif"]').evaluateAll((imgs) => imgs.filter((i) => i.naturalWidth === 593 && i.naturalHeight === 441 && i.complete).length), 0, 'no title cards');

    const qs = page.locator('article.question');
    for (let i = 0; i < 4; i++) await qs.nth(i).locator('input[value="2"]').check({ force: true });
    await page.waitForTimeout(1200);
    assert.equal(await page.locator('#exam-progress').innerText(), `4/${total}`);
    assert.equal(await page.locator('.question .option-feedback:visible').evaluateAll((f) => f.filter((x) => getComputedStyle(x, '::after').content.match(/[✓×]/)).length), 0, 'answers are not graded during the exam');
    await page.reload();
    assert.equal(await page.locator('.answer-radio:checked').count(), 4, 'answers survive a reload');

    await page.click('#exam-submit');
    assert.match(await page.locator('#exam-confirm-text').innerText(), new RegExp(String(total - 4)));
    await page.click('#exam-confirm-ok');
    await page.waitForURL(/\/jlpt\/r\/\d+/);
    assert.match(await page.locator('.astra-result-score').innerText(), new RegExp(`/${total}`));
    assert.equal(await page.locator('article.astra-reviewed').count(), total);
    assert.ok((await page.locator('input[data-correct="true"]').count()) === total, 'every question shows its key');

    await page.goto(BASE + '/me/progress');
    assert.equal(await page.locator('.astra-table').first().locator('tbody tr').count(), 1, 'exam listed on the progress page');
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});

test('JLPT mode: one question per screen (LyraPhi layout), switchable; Philia themes', async (t) => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'jlpt-focus', errors);
    await page.setViewportSize({ width: 1440, height: 900 });
    await login(page, 'e2e-focus-' + Date.now(), '/jlpt');
    const levels = await page.locator('select[name=level] option').allInnerTexts();
    if (levels.every((l) => /\(0 /.test(l))) {
      t.skip('question bank not imported');
      return;
    }
    assert.ok(await page.locator('input[name=view][value=paper]').isChecked(), 'paper is the first default');
    await page.selectOption('select[name=level]', 'N4');
    await page.check('input[name=template][value=quick]');
    await page.check('input[name=view][value=focus]');
    await page.click('#jlpt-start button.astra-btn.primary');
    await page.waitForURL(/\/jlpt\/s\/\d+/);
    await page.waitForTimeout(800);

    const shown = () => page.locator('.paper .question:not(.astra-off)');
    const total = await page.locator('article.question').count();
    assert.equal(await shown().count(), 1, 'one question on screen');
    assert.match(await page.locator('#exam-position').innerText(), new RegExp(`1 .* ${total}`));
    await shown().locator('.option').nth(1).click();
    await page.waitForTimeout(600);
    assert.equal(await page.locator('#exam-nav a.answered').count(), 1, 'the navigator marks the answer');
    await page.click('#exam-next');
    assert.match(await page.locator('#exam-position').innerText(), /^Soal 2 /);
    assert.ok(await page.locator('#exam-prev').isEnabled());

    // A reading question brings its passage along.
    const firstReading = await page.locator('#section-reading article.question').first().getAttribute('id');
    await page.click(`#exam-nav a[data-q="${firstReading}"]`);
    assert.equal(await shown().first().getAttribute('id'), firstReading);
    assert.equal(await page.locator('.astra-passage:not(.astra-off)').count(), 1, 'the passage is shown with its question');

    // Switching layouts keeps the answers and is remembered.
    await page.click('.astra-view-switch [data-view=paper]');
    assert.equal(await page.locator('.astra-off').count(), 0, 'the whole paper is back');
    await page.waitForTimeout(500);
    await page.reload();
    assert.ok(!(await page.evaluate(() => document.body.classList.contains('astra-focus'))), 'the layout choice is saved');
    assert.equal(await page.locator('.answer-radio:checked').count(), 1);
    await page.goto(BASE + '/jlpt');
    // (an exam is active, so there is no start form; the layout default is checked on a later start)

    // Philia themes are in the reader's theme list and apply everywhere.
    await page.evaluate(() => {
      localStorage.setItem('astraJLPT:web:v1:preferences', JSON.stringify({ remember: true, values: { theme: 'philia_dark' }, epoch: 1 }));
    });
    await page.goBack();
    await page.waitForTimeout(800);
    const themes = await page.locator('.theme-grid.originals input[name=theme]').evaluateAll((a) => a.map((i) => i.value));
    assert.ok(themes.includes('philia_light') && themes.includes('philia_dark'), 'both Philia themes are listed');
    assert.equal(await page.evaluate(() => document.body.dataset.theme), 'philia_dark');
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), 'rgb(11, 20, 48)');
    await page.goto(BASE + '/');
    assert.equal(await page.evaluate(() => getComputedStyle(document.body).backgroundColor), 'rgb(11, 20, 48)', 'the menu uses it too');
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});
