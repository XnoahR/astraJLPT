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
    if (!(await page.locator('.lesson').count())) {
      t.skip('Philia Space decks not imported');
      return;
    }
    assert.deepEqual(await page.locator('.tabs a').allInnerTexts(), ['N5', 'N4', 'N3']);
    await page.locator('.lesson').first().click();
    await page.waitForLoadState('load');
    const total = await page.locator('.study-card').count();
    assert.ok(total > 5);
    assert.equal(await page.locator('.study-card:visible').count(), 1, 'one card at a time');
    await page.keyboard.press('ArrowRight');
    assert.equal(await page.locator('#study-count').innerText(), `2 / ${total}`);

    await page.locator('.bar-actions .btn.primary').click();
    await page.waitForLoadState('load');
    const questions = JSON.parse(await page.locator('#quiz-data').textContent()).questions;
    assert.equal(questions.length, Math.min(20, total));
    // Answer the first question wrong: it comes back at the end.
    const first = questions[0];
    if (first.kind === 'reading') {
      await page.fill('.typed input', 'zzz');
      await page.keyboard.press('Enter');
    } else {
      await page.locator('.choice').nth((first.answer + 1) % 4).click();
    }
    assert.match(await page.locator('.verdict').innerText(), /Belum tepat/);
    // Then answer everything right, typing romaji for readings.
    const romaji = { 'がくせい': 'gakusei' };
    for (let i = 0; i < 40 && !(await page.locator('.summary').count()); i++) {
      await page.locator('.fb-actions .btn.primary').click();
      if (await page.locator('.summary').count()) break;
      const q = await page.evaluate(() => {
        const data = JSON.parse(document.getElementById('quiz-data').textContent);
        const prompt = document.querySelector('.quiz-prompt, .listen-btn');
        return { data, html: prompt && prompt.innerHTML, typed: !!document.querySelector('.typed') };
      });
      if (q.typed) {
        const match = q.data.questions.find((x) => x.kind === 'reading' && x.prompt === q.html);
        await page.fill('.typed input', romaji[match.accept[0]] || match.accept[0]);
        await page.keyboard.press('Enter');
      } else {
        const texts = await page.locator('.choice .choice-text').evaluateAll((b) => b.map((x) => x.innerHTML));
        const match = q.data.questions.find((x) => x.choices.length && JSON.stringify(x.choices) === JSON.stringify(texts));
        await page.locator('.choice').nth(match.answer).click();
      }
      assert.match(await page.locator('.verdict').innerText(), /Benar/);
    }
    assert.match(await page.locator('.summary .score').innerText(), new RegExp(`${questions.length - 1} dari ${questions.length}`));
    assert.equal(await page.locator('.missed li').count(), 1);

    await page.goto(BASE + '/latihan/kotoba');
    const stats = await page.locator('.lesson').first().locator('.lesson-stats').innerText();
    assert.match(stats, new RegExp(`${questions.length - 1} hafal`));
    assert.match(stats, /1 perlu diulang/);

    await page.goto(BASE + '/latihan/bunpou?level=N3');
    const groups = await page.locator('.lesson-group .section-title').allInnerTexts();
    assert.equal(groups.length, 2);
    assert.match(groups[0], /SOUMATOME/);
    assert.match(groups[1], /日本語の森/);
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors.filter((e) => !/latihan\/media/.test(e)), []);
});
