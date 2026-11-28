/* AstraRust account widget: language switch and login/account menu, added to
   the reader's topbar. Configuration comes from `window.AstraRust`, written by
   the server (src/site.rs). Its text is already localized, so the widget is
   marked translate="no" for assets/i18n.js. */
(() => {
  'use strict';
  const cfg = window.AstraRust;
  if (!cfg) return;
  const T = (key) => (cfg.t && cfg.t[key]) || key;

  function el(tag, attrs = {}, ...children) {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs)) if (v !== null && v !== undefined) node.setAttribute(k, v);
    node.append(...children);
    return node;
  }

  async function setLang(lang, button) {
    button.disabled = true;
    try {
      const res = await fetch('/api/lang', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ lang }),
      });
      if (!res.ok) throw new Error(await res.text());
      location.reload();
    } catch (e) {
      button.disabled = false;
      console.warn('AstraRust: cannot change language', e);
    }
  }

  function languageSwitch() {
    const group = el('div', { class: 'astra-lang', role: 'group', 'aria-label': T('widget.language') });
    const names = { id: T('widget.lang_id'), en: T('widget.lang_en') };
    for (const code of ['id', 'en']) {
      const button = el('button', {
        type: 'button',
        lang: code,
        'aria-pressed': String(cfg.lang === code),
        title: names[code],
      }, code.toUpperCase());
      button.addEventListener('click', () => {
        if (cfg.lang !== code) setLang(code, button);
      });
      group.append(button);
    }
    return group;
  }

  function accountMenu(user) {
    const avatar = user.avatar
      ? el('img', { class: 'astra-avatar', src: user.avatar, alt: '' })
      : el('span', { class: 'astra-avatar blank', 'aria-hidden': 'true' }, (user.name || '?').slice(0, 1).toUpperCase());
    const sync = el('span', { class: 'astra-sync', hidden: '' });
    const summary = el('summary', { 'aria-label': T('widget.account') }, avatar, el('span', { class: 'astra-name' }, user.name), sync);
    const panel = el('div', { class: 'astra-menu-panel' });
    const progressLink = el('a', { href: '/me/progress' }, T('widget.progress'));
    progressLink.addEventListener('click', (e) => {
      // Save this paper's latest answers first, so the progress page is current.
      if (!window.AstraRustSync) return;
      e.preventDefault();
      const go = () => { location.href = progressLink.href; };
      Promise.race([window.AstraRustSync.flush(), new Promise((r) => setTimeout(r, 2500))]).then(go, go);
    });
    panel.append(progressLink);
    if (user.admin) panel.append(el('a', { href: '/admin' }, T('widget.admin')));
    // Status from progress.js (only on paper pages).
    const syncText = { pending: T('widget.sync_pending'), saved: T('widget.sync_saved'), error: T('widget.sync_error') };
    document.addEventListener('astra:sync', (e) => {
      sync.hidden = false;
      sync.dataset.status = e.detail;
      sync.title = syncText[e.detail] || '';
      sync.setAttribute('aria-label', sync.title);
    });
    const logout = el('form', { method: 'post', action: '/auth/logout' },
      el('input', { type: 'hidden', name: 'next', value: cfg.next || '/' }),
      el('button', { type: 'submit' }, T('widget.logout')));
    panel.append(logout);
    const menu = el('details', { class: 'astra-menu' }, summary, panel);
    document.addEventListener('click', (e) => { if (menu.open && !menu.contains(e.target)) menu.open = false; });
    return menu;
  }

  function loginLinks() {
    const next = encodeURIComponent(cfg.next || location.pathname + location.search);
    const links = [];
    if (cfg.login && cfg.login.discord) {
      links.push(el('a', { class: 'astra-login', href: '/auth/discord?next=' + next }, T('widget.login_discord')));
    }
    if (cfg.login && cfg.login.dev) {
      links.push(el('a', { class: 'astra-login astra-dev', href: '/auth/dev?next=' + next }, T('widget.login_dev')));
    }
    return links;
  }

  function build() {
    const bar = document.querySelector('.topbar');
    if (!bar || bar.querySelector('.astra-account')) return;
    // The wordmark leads to the home menu (the reader's catalog is one of its choices).
    const brand = bar.querySelector('a.wordmark');
    if (brand) brand.setAttribute('href', '/');
    const box = el('div', { class: 'astra-account', translate: 'no' },
      el('a', { class: 'astra-jlpt-link', href: '/jlpt' }, T('widget.jlpt')),
      languageSwitch());
    if (cfg.user) box.append(accountMenu(cfg.user));
    else box.append(...loginLinks());
    const settings = bar.querySelector(':scope > #settings');
    if (settings) bar.insertBefore(box, settings);
    else bar.append(box);
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', build);
  else build();
})();
