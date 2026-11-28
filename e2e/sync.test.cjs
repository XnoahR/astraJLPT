// Fase 1: progress follows the account across devices; conflicts keep the
// most recent answer change and archive the other version.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, PAPER, launch, device, login, answer, answered, flush } = require('./lib.cjs');

const offline = (page) => page.evaluate(() => { window.fetch = () => Promise.reject(new Error('offline (test)')); });
const reload = async (page) => { await page.goto(BASE + PAPER); await page.waitForTimeout(1500); };

test('two devices, conflicts, live update, progress page', async () => {
  const errors = [];
  const browser = await launch();
  const user = 'e2e-sync-' + Date.now();
  try {
    const A = await device(browser, 'A', errors);
    const B = await device(browser, 'B', errors);
    await login(A, user); await answer(A, 0, 3); await A.waitForTimeout(300); await flush(A);
    await login(B, user);
    assert.equal(await answered(B), 'q001', 'B gets A\'s answer');

    // server newer wins: A answers offline, B answers later
    await offline(A); await answer(A, 1, 4); await A.waitForTimeout(2500);
    await answer(B, 2, 1); await B.waitForTimeout(300); await flush(B);
    await reload(A);
    assert.equal(await answered(A), 'q001,q003');

    // local newer wins: B answers, then A answers offline later
    await reload(B); await answer(B, 3, 2); await B.waitForTimeout(300); await flush(B);
    await offline(A); await answer(A, 4, 2); await A.waitForTimeout(2500);
    await reload(A); await flush(A);
    await reload(B);
    assert.equal(await answered(B), 'q001,q003,q005');

    // B open with old answers only scrolls: refused, page updates without reload
    await flush(B);
    await answer(A, 6, 4); await A.waitForTimeout(300); await flush(A);
    await B.evaluate(() => window.scrollBy(0, 900)); await B.waitForTimeout(600);
    await flush(B); await B.waitForTimeout(800);
    assert.equal(await answered(B), 'q001,q003,q005,q007');

    // the account menu's progress link waits for the sync
    await answer(A, 5, 1); await A.waitForTimeout(200);
    await A.evaluate(() => window.scrollTo(0, 0)); await A.waitForTimeout(200);
    await A.locator('.astra-menu > summary').click();
    await A.locator('.astra-menu-panel a[href="/me/progress"]').click();
    await A.waitForURL('**/me/progress');
    assert.deepEqual((await A.locator('.astra-progress tbody tr td:nth-child(2)').allInnerTexts()).map((s) => s.trim()), ['5/70']);

    // another account in the same browser does not see this account's answers
    await A.goto(BASE + PAPER);
    await A.locator('.astra-menu > summary').click();
    await A.locator('.astra-menu-panel button[type=submit]').click();
    await A.waitForLoadState('load');
    await login(A, user + '-other');
    assert.equal(await answered(A), '');
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});

test('settings → browser → forget all saved data keeps the account progress', async () => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'forget', errors);
    await login(page, 'e2e-forget-' + Date.now());
    await page.waitForTimeout(1000);
    await answer(page, 0, 3); await answer(page, 1, 2); await page.waitForTimeout(300); await flush(page);

    // The reader's own buttons: open settings, Browser tab, forget, confirm.
    await page.click('#settings > summary');
    await page.locator('input[name=settings-view][value=browser]').check({ force: true });
    await page.click('#forget');
    await page.click('#forget-dialog .warning-confirm');
    await page.waitForTimeout(300);
    await reload(page);
    assert.equal(await answered(page), '', 'this browser is empty and saving is off');

    // Saving back on: the account's answers come back, nothing is overwritten.
    await page.click('#settings > summary');
    await page.locator('input[name=settings-view][value=browser]').check({ force: true });
    await page.locator('#remember').check();
    await page.keyboard.press('Escape');
    await reload(page);
    assert.equal(await answered(page), 'q001,q002', 'answers restored from the account');
    await answer(page, 4, 1); await page.waitForTimeout(300); await flush(page);

    const other = await device(browser, 'forget-2', errors);
    await other.context().addCookies(await page.context().cookies());
    await reload(other);
    assert.equal(await answered(other), 'q001,q002,q005', 'the account kept every answer');
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});
