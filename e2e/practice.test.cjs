// Fase 5: practice with the Philia Space decks (Kotoba, Bunpou): lessons,
// study cards, quiz with typed readings and retries, progress per lesson.
// Needs the decks in the test database (run.sh imports them when available).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, launch, device, login } = require('./lib.cjs');

test('practice: hub, lessons, study, quiz, progress', async (t) => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'practice', errors);
    await page.goto(BASE + '/');
    assert.equal(await page.locator('a.astra-menu-card').first().getAttribute('href'), '/latihan');
    await login(page, 'e2e-practice-' + Date.now(), '/latihan');
    assert.deepEqual(await page.locator('a.astra-menu-card').evaluateAll((a) => a.map((x) => x.getAttribute('href'))), ['/index.html', '/latihan/kotoba', '/latihan/bunpou']);
    assert.equal(await page.locator('.astra-menu-card.is-soon').count(), 1, 'kanji comes later');

    await page.goto(BASE + '/latihan/kotoba');
    if (!(await page.locator('.practice-lesson').count())) {
      t.skip('Philia Space decks not imported');
      return;
    }
    assert.deepEqual(await page.locator('.practice-levels a').allInnerTexts(), ['N5', 'N4', 'N3']);
    await page.locator('.practice-lesson').first().click();
    await page.waitForLoadState('load');
    const total = await page.locator('.study-card').count();
    assert.ok(total > 5);
    assert.equal(await page.locator('.study-card:visible').count(), 1, 'one card at a time');
    await page.keyboard.press('ArrowRight');
    assert.equal(await page.locator('#study-count').innerText(), `2 / ${total}`);

    await page.locator('.practice-quiz-link').click();
    await page.waitForLoadState('load');
    const questions = JSON.parse(await page.locator('#quiz-data').textContent()).questions;
    assert.equal(questions.length, Math.min(20, total));
    // Answer the first question wrong: it comes back at the end.
    const first = questions[0];
    if (first.kind === 'reading') {
      await page.fill('.quiz-type input', 'zzz');
      await page.keyboard.press('Enter');
    } else {
      await page.locator('.quiz-choice').nth((first.answer + 1) % 4).click();
    }
    assert.match(await page.locator('.quiz-verdict').innerText(), /Belum tepat/);
    // Then answer everything right, typing romaji for readings.
    const romaji = { 'がくせい': 'gakusei' };
    for (let i = 0; i < 40 && !(await page.locator('.quiz-done').count()); i++) {
      await page.locator('.quiz-next').click();
      if (await page.locator('.quiz-done').count()) break;
      const q = await page.evaluate(() => {
        const data = JSON.parse(document.getElementById('quiz-data').textContent);
        const prompt = document.querySelector('.quiz-prompt, .quiz-listen');
        return { data, html: prompt && prompt.innerHTML, typed: !!document.querySelector('.quiz-type') };
      });
      if (q.typed) {
        const match = q.data.questions.find((x) => x.kind === 'reading' && x.prompt === q.html);
        await page.fill('.quiz-type input', romaji[match.accept[0]] || match.accept[0]);
        await page.keyboard.press('Enter');
      } else {
        const texts = await page.locator('.quiz-choice .quiz-text').evaluateAll((b) => b.map((x) => x.innerHTML));
        const match = q.data.questions.find((x) => x.choices.length && JSON.stringify(x.choices) === JSON.stringify(texts));
        await page.locator('.quiz-choice').nth(match.answer).click();
      }
      assert.match(await page.locator('.quiz-verdict').innerText(), /Benar/);
    }
    assert.match(await page.locator('.quiz-score').innerText(), new RegExp(`${questions.length - 1} dari ${questions.length}`));
    assert.equal(await page.locator('.quiz-missed li').count(), 1);

    await page.goto(BASE + '/latihan/kotoba');
    const stats = await page.locator('.practice-lesson').first().locator('.practice-lesson-stats').innerText();
    assert.match(stats, new RegExp(`${questions.length - 1} hafal`));
    assert.match(stats, /1 perlu diulang/);

    await page.goto(BASE + '/latihan/bunpou?level=N3');
    assert.deepEqual(await page.locator('.practice-group h2').allInnerTexts(), ['SOUMATOME', '日本語の森']);
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors.filter((e) => !/latihan\/media/.test(e)), []);
});
