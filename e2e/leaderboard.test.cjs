// PRD 011 + 012: what a user does shows up in the superadmin history, and on
// the leaderboard (best JLPT-type exam per level, answers this week, hiding).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, PAPER, launch, device, login, answer, flush } = require('./lib.cjs');

test('leaderboard and superadmin history', async (t) => {
  const errors = [];
  const browser = await launch();
  try {
    const page = await device(browser, 'lb', errors);
    const name = 'e2e-lb-' + Date.now();
    await login(page, name, '/jlpt');
    const levels = await page.locator('select[name=level] option').allInnerTexts();
    if (levels.every((l) => /\(0 /.test(l))) {
      t.skip('question bank not imported');
      return;
    }

    // Two paper answers (q001 right is not assumed: only counted).
    await page.goto(BASE + PAPER);
    await page.waitForTimeout(1000);
    await answer(page, 0, 1); await answer(page, 1, 2); await page.waitForTimeout(300); await flush(page);

    // A full JLPT-type exam at N4 with three answers.
    await page.goto(BASE + '/jlpt');
    await page.selectOption('select[name=level]', 'N4');
    await page.check('input[name=template][value=jlpt]');
    await page.click('#jlpt-start button.astra-btn.primary');
    await page.waitForURL(/\/jlpt\/s\/\d+/);
    const qs = page.locator('article.question');
    const total = await qs.count();
    for (let i = 0; i < 3; i++) await qs.nth(i).locator('input[value="1"]').check({ force: true });
    await page.waitForTimeout(1200);
    await page.click('#exam-submit');
    await page.click('#exam-confirm-ok');
    await page.waitForURL(/\/jlpt\/r\/\d+/);

    // Leaderboard: the menu links to it; the exam is ranked at N4.
    await page.goto(BASE + '/leaderboard?board=jlpt&level=N4');
    const mine = page.locator('.lb-row.is-me');
    assert.equal(await mine.count(), 1, 'ranked on the N4 exam board');
    assert.match(await mine.locator('.lb-value').innerText(), /^\d+%$/);
    assert.match(await mine.locator('small').innerText(), new RegExp(`/${total} `));
    await page.click('.lb-tabs a[href*="board=week"]');
    assert.equal(await page.locator('.lb-row.is-me .lb-value').innerText(), '5', '2 paper + 3 exam answers this week');
    assert.match(await page.locator('.lb-row.is-me small').innerText(), /paper 2 · ujian 3/);

    // Hide, then show again.
    await page.click('.lb-self button[value="1"]');
    assert.equal(await page.locator('.lb-row.is-me').count(), 0, 'hidden from the board');
    assert.match(page.url(), /board=week/, 'back on the same board');
    await page.click('.lb-self button[value="0"]');
    assert.equal(await page.locator('.lb-row.is-me').count(), 1);

    // The community bot's image and JSON (token only).
    const token = process.env.ASTRA_E2E_BOT_TOKEN;
    if (token) {
      const api = page.context().request;
      assert.equal((await api.get(BASE + '/api/bot/leaderboard.png?board=jlpt&level=N4')).status(), 401, 'no token, no image');
      assert.equal((await api.get(BASE + '/api/bot/leaderboard.png', { headers: { Authorization: 'Bearer wrong' } })).status(), 401);
      const auth = { headers: { Authorization: 'Bearer ' + token } };
      const png = await api.get(BASE + '/api/bot/leaderboard.png?board=jlpt&level=N4', auth);
      assert.equal(png.status(), 200);
      assert.equal(png.headers()['content-type'], 'image/png');
      assert.ok((await png.body()).subarray(1, 4).toString() === 'PNG');
      const data = await (await api.get(BASE + '/api/bot/leaderboard?board=week', auth)).json();
      assert.equal(data.board, 'week');
      assert.ok(data.rows.some((r) => r.name === name && r.value === '5'), 'this week, as on the page');
      assert.match(data.url, /\/leaderboard\?board=week$/);
    }

    // The public API: no key, open CORS, numbers plus display texts, no ids.
    {
      const api = page.context().request;
      const res = await api.get(BASE + '/api/public/leaderboard?board=jlpt&level=n4&limit=100');
      assert.equal(res.status(), 200);
      assert.equal(res.headers()['access-control-allow-origin'], '*');
      const data = await res.json();
      assert.equal(data.level, 'N4');
      const row = data.rows.find((r) => r.name === name);
      assert.ok(row, 'ranked in the public API');
      assert.equal(row.score.total, total);
      assert.equal(typeof row.score.percent, 'number');
      assert.match(row.display.value, /^\d+%$/);
      assert.ok(!JSON.stringify(data).includes('user_id') && !('discord_id' in row));
      const week = await (await api.get(BASE + '/api/public/leaderboard?board=week&lang=en')).json();
      assert.equal(week.level, null);
      assert.equal(week.lang, 'en');
      assert.deepEqual(week.rows.find((r) => r.name === name).score, { answers: 5, paper: 2, exam: 3, practice: 0 });
      const bad = await api.get(BASE + '/api/public/leaderboard?board=nope');
      assert.equal(bad.status(), 400);
      assert.match((await bad.json()).error, /board must be/);
    }

    // Superadmin history.
    const password = process.env.ASTRA_E2E_SUPER_PASSWORD;
    if (!password) return;
    const sup = await device(browser, 'super-history', errors);
    await sup.goto(BASE + '/admin/raychi');
    await sup.fill('input[name=password]', password);
    await sup.click('button.astra-btn.primary');
    await sup.fill('input[name=q]', name);
    await sup.click('.super-search button');
    await sup.click(`.super-user:has-text("${name}")`);
    const kinds = await sup.locator('.super-act-kind').allInnerTexts();
    for (const k of ['Paper', 'Mulai ujian', 'Selesai ujian', 'Buka pembahasan']) assert.ok(kinds.includes(k), `activity has "${k}"`);

    await sup.click('.super-act-paper a');
    await sup.waitForURL(/\/paper\//);
    assert.ok((await sup.locator('.super-answers tbody tr').count()) > 10, 'every question of the paper');
    assert.equal(await sup.locator('.super-verdict.ok, .super-verdict.bad').count(), 2, 'the two answers are graded');

    await sup.goBack();
    await sup.click('.super-act-exam_finish a');
    await sup.waitForURL(/\/exam\/\d+$/);
    await sup.waitForLoadState('load');
    assert.equal(await sup.locator('article.astra-reviewed').count(), total, 'the exam review, with keys');
    assert.equal(await sup.locator('.answer-radio:checked').count(), 3);
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});
