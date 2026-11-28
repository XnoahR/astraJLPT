// Shared helpers for the browser tests.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright-core');

const BASE = process.env.ASTRA_E2E_URL || 'http://127.0.0.1:8790';
const PAPER = '/papers/N4_workbook_2018.html';

/** Chromium: $ASTRA_E2E_CHROME, else the newest browser in Playwright's cache. */
function chromePath() {
  if (process.env.ASTRA_E2E_CHROME) return process.env.ASTRA_E2E_CHROME;
  const cache = path.join(process.env.HOME || '', '.cache/ms-playwright');
  const dirs = fs.existsSync(cache) ? fs.readdirSync(cache).filter((d) => /^chromium-\d+$/.test(d)).sort().reverse() : [];
  for (const d of dirs) {
    const exe = path.join(cache, d, 'chrome-linux64/chrome');
    if (fs.existsSync(exe)) return exe;
  }
  return undefined; // let Playwright look for its own browser
}

async function launch() {
  return chromium.launch({ executablePath: chromePath() });
}

async function device(browser, name, errors) {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 860 } })).newPage();
  page.on('pageerror', (e) => errors.push(`${name}: ${e.message}`));
  return page;
}

async function login(page, user, next = PAPER) {
  await page.goto(BASE + '/auth/dev?next=' + encodeURIComponent(next));
  await page.fill('input[name=name]', user);
  await page.click('button.astra-btn.primary');
  await page.waitForLoadState('load');
  await page.waitForTimeout(300);
}

const answer = (page, i, n) => page.locator('article.question').nth(i).locator(`input[value="${n}"]`).check({ force: true });
const answered = (page) => page.evaluate(() =>
  [...document.querySelectorAll('article.question input:checked')].map((i) => i.closest('article').id.replace('vocab-', '')).join(','));
const flush = (page) => page.evaluate(() => window.AstraRustSync.flush());

module.exports = { BASE, PAPER, launch, device, login, answer, answered, flush };
