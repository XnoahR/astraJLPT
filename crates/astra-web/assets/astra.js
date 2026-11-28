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
    const summary = el('summary', { 'aria-label': T('widget.account') }, avatar, el('span', { class: 'astra-name' }, user.name));
    const panel = el('div', { class: 'astra-menu-panel' });
    if (user.admin) panel.append(el('a', { href: '/admin' }, T('widget.admin')));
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
    const box = el('div', { class: 'astra-account', translate: 'no' }, languageSwitch());
    if (cfg.user) box.append(accountMenu(cfg.user));
    else box.append(...loginLinks());
    const settings = bar.querySelector(':scope > #settings');
    if (settings) bar.insertBefore(box, settings);
    else bar.append(box);
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', build);
  else build();
})();
