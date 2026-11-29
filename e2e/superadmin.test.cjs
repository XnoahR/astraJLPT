// PRD 010: superadmin console at /admin/raychi (password from the env hash),
// user list, roles, blocking.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { BASE, launch, device, login } = require('./lib.cjs');

const CONSOLE = BASE + '/admin/raychi';

test('superadmin: password login, list, role, block', async (t) => {
  const password = process.env.ASTRA_E2E_SUPER_PASSWORD;
  if (!password) {
    t.skip('run through run.sh (sets the superadmin password)');
    return;
  }
  const errors = [];
  const browser = await launch();
  try {
    // A member who will be managed.
    const member = await device(browser, 'member', errors);
    const name = 'e2e-member-' + Date.now();
    await login(member, name, '/');
    const admin = await member.request.get(BASE + '/admin');
    assert.equal(admin.status(), 403, 'not an admin yet');

    const sup = await device(browser, 'super', errors);
    await sup.goto(CONSOLE);
    assert.equal(await sup.locator('input[name=password]').count(), 1, 'the login form');
    const res = await sup.request.get(CONSOLE);
    assert.equal(res.headers()['cache-control'], 'no-store');

    await sup.fill('input[name=password]', 'wrong-password-123');
    await sup.click('button.astra-btn.primary');
    assert.match(await sup.locator('.astra-notice.error').innerText(), /salah|Wrong/);

    await sup.fill('input[name=password]', password);
    await sup.click('button.astra-btn.primary');
    await sup.waitForSelector('.super-table');
    const cookie = (await sup.context().cookies()).find((c) => c.name === 'astra_super');
    assert.ok(cookie && cookie.httpOnly && cookie.sameSite === 'Strict' && cookie.path === '/admin/raychi');

    // Find the member, make them admin.
    await sup.fill('input[name=q]', name);
    await sup.click('.super-search button');
    assert.equal(await sup.locator('.super-table tbody tr').count(), 1);
    await sup.click(`.super-user:has-text("${name}")`);
    await sup.selectOption('select[name=role]', 'admin');
    await sup.click('.super-inline button');
    await sup.waitForURL(/done=role/);
    assert.equal((await member.request.get(BASE + '/admin')).status(), 200, 'the role opens /admin');

    // Block: signed out at once, cannot sign in again.
    await sup.click('button[value=block]');
    await sup.waitForURL(/done=block/);
    assert.equal(await sup.locator('.super-badge.is-blocked').count(), 1);
    assert.equal((await member.request.get(BASE + '/admin')).status(), 401, 'the session ended');
    await member.goto(BASE + '/auth/dev?next=/');
    await member.fill('input[name=name]', name);
    const [resp] = await Promise.all([member.waitForResponse((r) => r.url().includes('/auth/dev') && r.request().method() === 'POST'), member.click('button.astra-btn.primary')]);
    assert.equal(resp.status(), 403, 'a blocked account cannot sign in');

    // Filter and unblock.
    await sup.goto(CONSOLE + '?filter=blocked');
    assert.ok(await sup.locator(`.super-user:has-text("${name}")`).count());
    await sup.click(`.super-user:has-text("${name}")`);
    await sup.click('button[value=unblock]');
    await sup.waitForURL(/done=unblock/);
    await login(member, name, '/');
    assert.equal((await member.request.get(BASE + '/admin')).status(), 200, 'can sign in again, still admin');

    // Sign out of the console.
    await sup.goto(CONSOLE);
    await sup.click('.super-head button');
    await sup.waitForSelector('input[name=password]');
    const after = await sup.request.get(CONSOLE + '/u/1');
    assert.match(after.url(), /\/admin\/raychi$/, 'signed out: user pages send back to the login');
  } finally {
    await browser.close();
  }
  assert.deepEqual(errors, []);
});
