/* Practice (Kotoba, Bunpou): study cards one at a time, then a quiz.
 * Without JavaScript the study page lists every card; this script shows one
 * card at a time, plays audio, draws the pitch accent and runs the quiz. */
(() => {
  'use strict';
  const $ = (s, root = document) => root.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];
  const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  const ICON = (d) => `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${d}</svg>`;
  const ICONS = {
    audio: ICON('<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>'),
    check: ICON('<path d="M20 6 9 17l-5-5"/>'),
    x: ICON('<path d="M18 6 6 18"/><path d="m6 6 12 12"/>'),
    next: ICON('<path d="m9 18 6-6-6-6"/>'),
  };

  // ---- audio --------------------------------------------------------
  let playing = null;
  let playingButton = null;
  function play(src, button) {
    if (!src) return;
    if (playing) playing.pause();
    if (playingButton) playingButton.classList.remove('is-playing');
    playing = new Audio(src);
    playingButton = button || null;
    if (playingButton) playingButton.classList.add('is-playing');
    const done = () => playingButton && playingButton.classList.remove('is-playing');
    playing.addEventListener('ended', done);
    playing.play().catch(done);
  }
  document.addEventListener('click', (e) => {
    const b = e.target.closest('[data-audio]');
    if (b) play(b.dataset.audio, b);
  });

  // ---- furigana and translation toggles (remembered on this device) ------
  try {
    if (localStorage.getItem('astra:practice:translation') === 'hide') document.body.classList.add('hide-translation');
  } catch (e) {}
  function toggle(button, key, bodyClass) {
    if (!button) return;
    const sync = () => button.setAttribute('aria-pressed', String(!document.body.classList.contains(bodyClass)));
    sync();
    button.addEventListener('click', () => {
      const hidden = document.body.classList.toggle(bodyClass);
      try { localStorage.setItem(key, hidden ? 'hide' : 'show'); } catch (e) {}
      sync();
    });
  }
  toggle($('#toggle-furigana'), 'astra:practice:furigana', 'hide-furigana');
  toggle($('#toggle-translation'), 'astra:practice:translation', 'hide-translation');
  // A hidden translation shows when tapped.
  document.addEventListener('click', (e) => {
    const tr = e.target.closest('.hide-translation .tr');
    if (tr) tr.classList.toggle('revealed');
  });

  // ---- pitch accent: a line over the high morae, a tick where it changes ----
  function moras(k) {
    const out = [];
    const small = 'ゃゅょぁぃぅぇぉゎャュョァィゥェォヮ';
    for (const c of [...k.replace(/[^ぁ-ゖァ-ヺー]/g, '')]) {
      if (out.length && small.includes(c)) out[out.length - 1] += c;
      else out.push(c);
    }
    return out;
  }
  function pitchHtml(n, m) {
    const high = (i) => (n === 0 ? i > 0 : n === 1 ? i === 0 : i > 0 && i < n);
    const type = n === 0 ? '平板' : n === 1 ? '頭高' : n === m.length ? '尾高' : '中高';
    const spans = m.map((k, i) => {
      const cls = ['mora', high(i) ? 'hi' : 'lo'];
      if (i < m.length - 1 ? high(i) !== high(i + 1) : n === m.length) cls.push('turn');
      return `<span class="${cls.join(' ')}">${k}</span>`;
    }).join('');
    return `<span class="pitch-word" title="${type} [${n}]">${spans}</span><span class="pitch-type">${type} ${n}</span>`;
  }
  for (const host of $$('.pitch')) {
    const SEP = /[・、,，\/／;；\s]+/;
    const ns = (host.dataset.pitch || '').split(SEP).filter(Boolean);
    const rs = (host.dataset.reading || '').split(SEP).filter(Boolean);
    if (!ns.length) continue;
    const parts = rs.map((r, i) => {
      const n = parseInt(ns[i], 10), m = moras(r);
      return !isNaN(n) && m.length && n <= m.length ? pitchHtml(n, m) : `<span class="pitch-word">${r}</span>`;
    });
    host.innerHTML = parts.join('<span class="pitch-sep">・</span>');
  }

  // ---- study: one card at a time ---------------------------------------
  const cards = $$('.study-card');
  if (cards.length) {
    document.body.classList.add('study-js');
    const count = $('#study-count');
    const meter = $('#study-meter');
    let at = 0;
    const fromHash = Number((location.hash.match(/^#card-(\d+)$/) || [])[1]);
    if (fromHash >= 1 && fromHash <= cards.length) at = fromHash - 1;
    function show(i, scroll) {
      at = Math.max(0, Math.min(cards.length - 1, i));
      cards.forEach((c, n) => { c.hidden = n !== at; });
      count.textContent = (at + 1) + ' / ' + cards.length;
      if (meter) meter.style.width = (100 * (at + 1) / cards.length) + '%';
      $('#study-prev').disabled = at === 0;
      $('#study-next').disabled = at === cards.length - 1;
      history.replaceState(null, '', '#card-' + (at + 1));
      if (scroll) window.scrollTo({ top: 0, behavior: reduceMotion ? 'auto' : 'smooth' });
    }
    $('#study-prev').addEventListener('click', () => show(at - 1, true));
    $('#study-next').addEventListener('click', () => show(at + 1, true));
    document.addEventListener('keydown', (e) => {
      if (e.target.closest('input, textarea, select, details[open]') || e.altKey || e.ctrlKey || e.metaKey) return;
      if (e.key === 'ArrowRight') show(at + 1, true);
      else if (e.key === 'ArrowLeft') show(at - 1, true);
      else if (e.key === ' ' && !e.target.closest('button, a')) {
        const b = $('.word-actions [data-audio]', cards[at]);
        if (b) { e.preventDefault(); play(b.dataset.audio, b); }
      }
    });
    // Swipe between cards on touch screens (not on the clip row, which scrolls).
    let x0 = null;
    document.addEventListener('touchstart', (e) => { x0 = e.target.closest('.clips') ? null : e.touches[0].clientX; }, { passive: true });
    document.addEventListener('touchend', (e) => {
      if (x0 === null) return;
      const dx = e.changedTouches[0].clientX - x0;
      x0 = null;
      if (Math.abs(dx) > 70) show(at + (dx < 0 ? 1 : -1), true);
    }, { passive: true });
    show(at, false);
  }

  // ---- quiz ----------------------------------------------------------
  const dataNode = $('#quiz-data');
  if (!dataNode) return;
  const data = JSON.parse(dataNode.textContent);
  const T = (k, args) => {
    let s = data.t['quiz.' + k] || k;
    for (const [name, v] of Object.entries(args || {})) s = s.replace('{' + name + '}', v);
    return s;
  };
  const root = $('#quiz');
  const counter = $('#quiz-count');
  const meter = $('#quiz-meter');
  const queue = data.questions.map((q) => ({ ...q, tries: 0 }));
  const total = queue.length;
  const firstTry = new Map(); // note -> right on the first try
  let current = null;
  let answered = false;

  function el(tag, attrs, ...children) {
    const n = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (k === 'html') n.innerHTML = v;
      else if (k === 'class') n.className = v;
      else n.setAttribute(k, v);
    }
    for (const c of children) if (c !== null && c !== undefined && c !== false) n.append(c);
    return n;
  }
  const audioButton = (src) => el('button', { type: 'button', class: 'icon-btn', 'data-audio': src, 'aria-label': T('play'), html: ICONS.audio });

  function record(note, ok) {
    fetch('/api/latihan/answer', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ note, ok }),
    }).catch(() => {});
  }

  function ask(q) {
    switch (q.kind) {
      case 'meaning': return T('ask_meaning');
      case 'reverse': return T(data.deck === 'bunpou' ? 'ask_reverse_bunpou' : 'ask_reverse');
      case 'reading': return T('ask_reading');
      case 'listen': return T('ask_listen');
      default: return T('ask_blank');
    }
  }

  function updateProgress() {
    const done = firstTry.size;
    counter.textContent = T('progress', { i: Math.min(Math.max(done + (current && !firstTry.has(current.note) ? 1 : 0), 1), total), n: total });
    const pct = Math.round(100 * done / Math.max(1, total));
    meter.style.width = pct + '%';
    meter.parentElement.setAttribute('aria-valuenow', String(pct));
  }

  function next() {
    current = queue.shift() || null;
    answered = false;
    updateProgress();
    if (!current) return finish();
    render(current);
  }

  function render(q) {
    root.replaceChildren();
    const card = el('article', { class: 'quiz-card kind-' + q.kind });
    card.append(el('header', { class: 'quiz-head' },
      el('p', { class: 'eyebrow' }, el('span', {}, T('kind_' + q.kind)), q.tries > 0 ? el('span', { class: 'again' }, T('again')) : null),
      el('p', { class: 'quiz-ask' }, ask(q))));
    const stage = el('div', { class: 'quiz-stage' });
    if (q.kind === 'listen') {
      const b = el('button', { type: 'button', class: 'listen-btn', 'data-audio': q.audio, 'aria-label': T('play'), html: ICONS.audio });
      stage.append(b);
      setTimeout(() => play(q.audio, b), 200);
    } else {
      const plainLength = q.prompt.replace(/<rt>.*?<\/rt>|<[^>]*>/g, '').length;
      const size = q.kind === 'reverse' ? ' is-text' : q.kind !== 'blank' && plainLength > 5 ? ' is-long' : '';
      stage.append(el('div', { class: 'quiz-prompt' + size, lang: q.kind === 'reverse' ? 'id' : 'ja', html: q.prompt }));
      if (q.hint) stage.append(el('p', { class: 'tr quiz-hint', html: q.hint }));
    }
    card.append(stage);
    const body = el('div', { class: 'quiz-body' });
    card.append(body);

    if (q.kind === 'reading') {
      const id = 'answer-' + Math.random().toString(36).slice(2, 8);
      const form = el('form', { class: 'typed', autocomplete: 'off' });
      const input = el('input', { id, type: 'text', lang: 'ja', autocapitalize: 'off', autocomplete: 'off', spellcheck: 'false', enterkeyhint: 'done' });
      const preview = el('output', { class: 'typed-preview', for: id, 'aria-live': 'polite' });
      const submit = el('button', { type: 'submit', class: 'btn primary' }, T('check'));
      input.addEventListener('input', () => { preview.textContent = toKana(input.value, true); });
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        if (answered) return next();
        const typed = normalize(toKana(input.value, false));
        if (!typed) { input.focus(); return; }
        input.readOnly = true;
        submit.disabled = true;
        judge(q, q.accept.includes(typed), q.accept[0]);
      });
      form.append(el('label', { for: id, class: 'field-label' }, T('type_label')), el('div', { class: 'typed-row' }, input, submit), preview);
      body.append(form);
      root.append(card);
      input.focus({ preventScroll: true });
      return;
    }
    const list = el('ol', { class: 'choices' });
    q.choices.forEach((c, i) => {
      const b = el('button', { type: 'button', class: 'choice', lang: q.kind === 'meaning' ? 'id' : 'ja' },
        el('kbd', {}, String(i + 1)), el('span', { class: 'choice-text', html: c }), el('span', { class: 'choice-mark' }));
      b.addEventListener('click', () => choose(i));
      list.append(el('li', {}, b));
    });
    body.append(list, el('p', { class: 'hint' }, T('key_hint')));
    root.append(card);
  }

  function choose(i) {
    if (answered || !current) return;
    const buttons = $$('.choice', root);
    buttons.forEach((b) => { b.disabled = true; });
    buttons[current.answer].classList.add('is-right');
    $('.choice-mark', buttons[current.answer]).innerHTML = ICONS.check;
    if (i !== current.answer) {
      buttons[i].classList.add('is-wrong');
      $('.choice-mark', buttons[i]).innerHTML = ICONS.x;
    }
    judge(current, i === current.answer, null);
  }

  function judge(q, ok, expected) {
    answered = true;
    if (!firstTry.has(q.note)) {
      firstTry.set(q.note, ok);
      record(q.note, ok);
    }
    if (!ok) queue.push({ ...q, tries: q.tries + 1 }); // asked again at the end
    updateProgress();
    const info = data.cards[q.note] || {};
    const box = el('section', { class: 'feedback ' + (ok ? 'is-right' : 'is-wrong') });
    const verdict = el('p', { class: 'verdict', html: ok ? ICONS.check : ICONS.x });
    verdict.append(el('span', {}, ok ? T('right') : T('wrong')));
    box.append(verdict);
    if (!ok && expected) box.append(el('p', { class: 'expected', lang: 'ja' }, T('answer_was', { a: expected })));
    box.append(el('div', { class: 'fb-word' }, el('p', { class: 'fb-head', lang: 'ja', html: info.head || '' }), info.audio ? audioButton(info.audio) : null));
    if (info.reading) box.append(el('p', { class: 'fb-reading', lang: 'ja' }, info.reading));
    if (info.meaning) box.append(el('p', { class: 'fb-meaning', html: info.meaning }));
    if (info.example) {
      box.append(el('div', { class: 'fb-example' },
        info.example.audio ? audioButton(info.example.audio) : el('span', { class: 'icon-btn-space' }),
        el('div', {}, el('p', { class: 'jp', lang: 'ja', html: info.example.jp }), el('p', { class: 'tr', html: info.example.tr }))));
    }
    if (!ok) box.append(el('p', { class: 'later' }, T('later')));
    const go = el('button', { type: 'button', class: 'btn primary', html: ICONS.next });
    go.prepend(el('span', {}, queue.length ? T('next') : T('finish')));
    go.addEventListener('click', () => { if (answered) next(); });
    box.append(el('div', { class: 'fb-actions' }, go));
    $('.quiz-body', root).append(box);
    if (data.deck === 'kotoba' && q.kind !== 'listen' && info.audio) play(info.audio, $('.fb-word [data-audio]', box));
    go.focus({ preventScroll: true });
    box.scrollIntoView({ block: 'nearest', behavior: reduceMotion ? 'auto' : 'smooth' });
  }

  function finish() {
    root.replaceChildren();
    const right = [...firstTry.values()].filter(Boolean).length;
    const missed = [...firstTry.entries()].filter(([, ok]) => !ok).map(([n]) => n);
    const pct = Math.round(100 * right / Math.max(1, total));
    const card = el('article', { class: 'quiz-card summary' });
    card.append(el('header', { class: 'quiz-head' }, el('p', { class: 'eyebrow' }, T('done'))));
    card.append(el('div', { class: 'score' },
      el('p', { class: 'score-main' }, el('b', {}, String(right)), el('span', {}, ' / ' + total)),
      el('p', { class: 'score-pct' }, el('b', {}, pct + '%'), ' ' + T('accuracy')),
      el('p', { class: 'muted' }, T('score', { c: right, n: total }))));
    const body = el('div', { class: 'quiz-body' });
    if (missed.length) {
      body.append(el('h3', { class: 'section-title' }, T('missed'), el('span', { class: 'count' }, String(missed.length))));
      const ul = el('ul', { class: 'missed' });
      for (const n of missed) {
        const c = data.cards[n] || {};
        ul.append(el('li', {}, el('span', { lang: 'ja', class: 'missed-head', html: c.head || '' }), el('span', { class: 'muted', html: c.meaning || '' })));
      }
      body.append(ul);
    }
    body.append(el('div', { class: 'fb-actions' },
      el('a', { class: 'btn primary', href: location.pathname }, T('retry')),
      el('a', { class: 'btn', href: data.studyHref }, T('study')),
      el('a', { class: 'btn', href: data.listHref }, T('list'))));
    card.append(body);
    root.append(card);
    meter.style.width = '100%';
    $('.btn.primary', card).focus({ preventScroll: true });
  }

  document.addEventListener('keydown', (e) => {
    if (!current || e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.target.closest('input, details[open]')) return;
    if (!answered && /^[1-4]$/.test(e.key) && current.choices.length) choose(Number(e.key) - 1);
    else if (answered && e.key === 'Enter' && !e.target.closest('button, a')) { e.preventDefault(); next(); }
    else if (e.key === ' ' && current.kind === 'listen' && !answered && !e.target.closest('button')) { e.preventDefault(); play(current.audio, $('.listen-btn', root)); }
  });

  // ---- romaji → kana ------------------------------------------------
  const TABLE = {
    a: 'あ', i: 'い', u: 'う', e: 'え', o: 'お',
    ka: 'か', ki: 'き', ku: 'く', ke: 'け', ko: 'こ', ga: 'が', gi: 'ぎ', gu: 'ぐ', ge: 'げ', go: 'ご',
    sa: 'さ', si: 'し', shi: 'し', su: 'す', se: 'せ', so: 'そ', za: 'ざ', zi: 'じ', ji: 'じ', zu: 'ず', ze: 'ぜ', zo: 'ぞ',
    ta: 'た', ti: 'ち', chi: 'ち', tu: 'つ', tsu: 'つ', te: 'て', to: 'と', da: 'だ', di: 'ぢ', du: 'づ', de: 'で', do: 'ど',
    na: 'な', ni: 'に', nu: 'ぬ', ne: 'ね', no: 'の',
    ha: 'は', hi: 'ひ', hu: 'ふ', fu: 'ふ', he: 'へ', ho: 'ほ', ba: 'ば', bi: 'び', bu: 'ぶ', be: 'べ', bo: 'ぼ', pa: 'ぱ', pi: 'ぴ', pu: 'ぷ', pe: 'ぺ', po: 'ぽ',
    ma: 'ま', mi: 'み', mu: 'む', me: 'め', mo: 'も', ya: 'や', yu: 'ゆ', yo: 'よ',
    ra: 'ら', ri: 'り', ru: 'る', re: 'れ', ro: 'ろ', la: 'ら', li: 'り', lu: 'る', le: 'れ', lo: 'ろ',
    wa: 'わ', wi: 'うぃ', we: 'うぇ', wo: 'を', nn: 'ん', "n'": 'ん', vu: 'ゔ',
    kya: 'きゃ', kyu: 'きゅ', kyo: 'きょ', gya: 'ぎゃ', gyu: 'ぎゅ', gyo: 'ぎょ',
    sha: 'しゃ', shu: 'しゅ', she: 'しぇ', sho: 'しょ', sya: 'しゃ', syu: 'しゅ', syo: 'しょ',
    ja: 'じゃ', ju: 'じゅ', je: 'じぇ', jo: 'じょ', jya: 'じゃ', jyu: 'じゅ', jyo: 'じょ', zya: 'じゃ', zyu: 'じゅ', zyo: 'じょ',
    cha: 'ちゃ', chu: 'ちゅ', che: 'ちぇ', cho: 'ちょ', tya: 'ちゃ', tyu: 'ちゅ', tyo: 'ちょ',
    nya: 'にゃ', nyu: 'にゅ', nyo: 'にょ', hya: 'ひゃ', hyu: 'ひゅ', hyo: 'ひょ', bya: 'びゃ', byu: 'びゅ', byo: 'びょ',
    pya: 'ぴゃ', pyu: 'ぴゅ', pyo: 'ぴょ', mya: 'みゃ', myu: 'みゅ', myo: 'みょ', rya: 'りゃ', ryu: 'りゅ', ryo: 'りょ',
    fa: 'ふぁ', fi: 'ふぃ', fe: 'ふぇ', fo: 'ふぉ', thi: 'てぃ', dhi: 'でぃ',
    xa: 'ぁ', xi: 'ぃ', xu: 'ぅ', xe: 'ぇ', xo: 'ぉ', xya: 'ゃ', xyu: 'ゅ', xyo: 'ょ', xtu: 'っ', xtsu: 'っ', ltu: 'っ',
    '-': 'ー',
  };
  /** Romaji to hiragana; kana already typed stays. `live`: keep a trailing `n` (the next letter may make な…). */
  function toKana(input, live) {
    const s = input.toLowerCase();
    let out = '';
    let i = 0;
    while (i < s.length) {
      const c = s[i];
      if (/[bcdfghjklmpqrstvwxyz]/.test(c) && s[i + 1] === c) { out += 'っ'; i++; continue; }
      if (c === 'n' && i + 1 < s.length && /[bcdfghjklmpqrstvwxz]/.test(s[i + 1])) { out += 'ん'; i++; continue; }
      let hit = false;
      for (const len of [4, 3, 2, 1]) {
        const part = s.slice(i, i + len);
        if (part.length === len && TABLE[part]) { out += TABLE[part]; i += len; hit = true; break; }
      }
      if (hit) continue;
      if (c === 'n' && i === s.length - 1 && !live) { out += 'ん'; i++; continue; }
      out += c;
      i++;
    }
    return out;
  }
  function normalize(s) {
    return s.replace(/[ァ-ヶ]/g, (k) => String.fromCharCode(k.charCodeAt(0) - 0x60)).replace(/[\s（）()〜～・]/g, '');
  }

  next();
})();
