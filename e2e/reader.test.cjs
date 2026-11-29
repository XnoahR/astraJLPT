// Fase 0: the reader is served with Indonesian UI, ID/EN switch, login widget,
// and the question text is identical in both languages.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, PAPER, launch, device, login, answer } = require('./lib.cjs');

test('reader in Indonesian, switchable, question text untouched', async () => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'reader', errors);
    // Home menu: practice (the reader's catalog), exam and leaderboard; the rest comes later.
    await page.goto(BASE + '/');
    assert.equal(await page.locator('h1').first().innerText(), 'Mau belajar apa hari ini?');
    assert.deepEqual(await page.locator('a.astra-menu-card').evaluateAll((a) => a.map((x) => x.getAttribute('href'))), ['/latihan', '/jlpt', '/leaderboard']);
    assert.equal(await page.locator('.astra-menu-card.is-soon').count(), 2);
    await page.locator('a.astra-menu-card[href="/latihan"]').click();
    await page.waitForLoadState('load');
    await page.locator('a.astra-menu-card[href="/index.html"]').click();
    await page.waitForLoadState('load');
    assert.equal(await page.locator('h1').first().innerText(), 'Pilih levelmu.');
    assert.match(await page.locator('.astra-account').innerText(), /ID\s+EN/);
    assert.equal(await page.locator('a.wordmark').getAttribute('href'), '/', 'the wordmark leads back to the menu');

    await page.goto(BASE + PAPER);
    await page.waitForTimeout(500);
    await answer(page, 0, 1); // wrong answer (key is 3)
    await page.waitForTimeout(300);
    assert.equal(await page.locator('article.question').first().locator('.answer-announcement').innerText(), 'Salah. Coba lagi.');
    await page.reload();
    await page.waitForTimeout(500);
    const paperId = await page.locator('.paper').innerText();

    await Promise.all([page.waitForNavigation(), page.locator('.astra-lang button[lang=en]').click()]);
    await page.waitForTimeout(500);
    assert.match(await page.title(), /Official Practice Workbook/);
    assert.equal(await page.locator('.paper').innerText(), paperId.replace(/Benar/g, 'Correct').replace(/Salah; coba lagi/g, 'Incorrect; try again'),
      'question text must be identical in ID and EN');
    await Promise.all([page.waitForNavigation(), page.locator('.astra-lang button[lang=id]').click()]);

    await page.locator('.astra-login.astra-dev').click();
    await page.waitForURL(/\/auth\/dev/);
    await page.fill('input[name=name]', 'e2e-reader');
    await page.click('button.astra-btn.primary');
    await page.waitForLoadState('load');
    assert.equal(new URL(page.url()).pathname, PAPER, 'login returns to the paper');
    assert.match(await page.locator('.astra-account').innerText(), /e2e-reader/);
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});
