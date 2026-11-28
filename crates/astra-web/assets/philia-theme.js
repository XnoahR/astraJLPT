/* Philia themes (PRD 009): two palettes added to the reader's own theme list,
 * without changing the reader. The reader's theme-data.js (deferred) assigns
 * globalThis.AstraThemes; this runs first and adds the themes on assignment,
 * so app.js sees them as ordinary "original" themes: the settings panel lists
 * them, a saved choice restores, and the colour editor works. The matching
 * [data-theme] rules in astra.css paint them before app.js runs. */
(() => {
  'use strict';
  const theme = (id, dark, c) => {
    const editor = {
      ...c,
      'edge-strong': 'var(--edge)',
      'correct-ink': 'var(--correct)',
      'logo-primary': 'var(--accent)',
      'logo-secondary': 'var(--text)',
    };
    const colors = { accent: c.accent, bg: c.bg, correct: c.correct, edge: c.edge, muted: c.muted, raised: c.raised, text: c.text, wrong: c.wrong };
    return { colors, dark, editorColors: { auto: editor, sub: editor, text: editor }, id, name: id };
  };
  const PHILIA = [
    theme('philia_light', false, {
      bg: '#f3f8fd', raised: '#e2edf8', text: '#13284a', muted: '#4c6285', accent: '#1d6db5',
      correct: '#1e7a52', wrong: '#c0364e', edge: '#8faacb', 'edge-soft': '#cddcec',
    }),
    theme('philia_dark', true, {
      bg: '#0b1430', raised: '#13214a', text: '#e6eefc', muted: '#9fb3d8', accent: '#8ee8ff',
      correct: '#7ee0a8', wrong: '#ff8a9a', edge: '#3b5288', 'edge-soft': '#1f2e5c',
    }),
  ];

  /** Theme cards in the settings panel, next to the reader's originals. */
  function addCards() {
    const grid = document.querySelector('.theme-grid.originals');
    if (!grid) return;
    for (const t of PHILIA) {
      if (grid.querySelector('input[value="' + t.id + '"]')) continue;
      const card = document.createElement('label');
      const input = document.createElement('input');
      const name = document.createElement('span');
      card.className = 'theme-card astra-philia-card';
      card.style.setProperty('--preview-bg', t.colors.bg);
      card.style.setProperty('--preview-text', t.colors.accent);
      input.type = 'radio';
      input.name = 'theme';
      input.id = 'theme-' + t.id;
      input.value = t.id;
      name.textContent = t.name;
      card.append(input, name);
      grid.append(card);
    }
  }

  function add(data) {
    if (data && Array.isArray(data.originals)) {
      for (const t of PHILIA) if (!data.originals.some((o) => o.id === t.id)) data.originals.push(t);
      addCards();
    }
    return data;
  }

  if (globalThis.AstraThemes) {
    add(globalThis.AstraThemes);
  } else {
    let value;
    Object.defineProperty(globalThis, 'AstraThemes', {
      configurable: true,
      enumerable: true,
      get: () => value,
      set: (v) => { value = add(v); },
    });
  }
})();
