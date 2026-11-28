/* Practice (Kotoba, Bunpou): study cards one by one, then a quiz.
 * The study page works without JavaScript (all cards listed); this script
 * shows one card at a time, plays audio, and runs the quiz. */
(() => {
  'use strict';
  const $ = (s, root = document) => root.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];

  // ---- audio --------------------------------------------------------
  let playing = null;
  function play(src) {
    if (!src) return;
    if (playing) playing.pause();
    playing = new Audio(src);
    playing.play().catch(() => {});
  }
  document.addEventListener('click', (e) => {
    const b = e.target.closest('button.play[data-audio]');
    if (b) play(b.dataset.audio);
  });

  // ---- furigana and translation toggles (remembered on this device) ------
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
  try {
    if (localStorage.getItem('astra:practice:translation') === 'hide') document.body.classList.add('hide-translation');
  } catch (e) {}
  toggle($('#toggle-furigana'), 'astra:practice:furigana', 'hide-furigana');
  toggle($('#toggle-translation'), 'astra:practice:translation', 'hide-translation');
  // A hidden translation shows when tapped.
  document.addEventListener('click', (e) => {
    const tr = e.target.closest('.hide-translation .tr');
    if (tr) tr.classList.toggle('revealed');
  });

  // ---- pitch accent graph (number + kana reading), as on the Anki cards ----
  function moras(k) {
    const out = [];
    const small = 'ゃゅょぁぃぅぇぉゎャュョァィゥェォヮ';
    for (const c of [...k.replace(/[^ぁ-ゖァ-ヺー]/g, '')]) {
      if (out.length && small.includes(c)) out[out.length - 1] += c;
      else out.push(c);
    }
    return out;
  }
  function graph(n, m) {
    const narrow = window.innerWidth < 640;
    const hi = [];
    for (let i = 0; i <= m.length; i++) hi.push(n === 0 ? i > 0 : n === 1 ? i === 0 : i > 0 && i < n);
    const step = narrow ? 24 : 30, W = step * (m.length + 1), H = narrow ? 44 : 50, y0 = 10, y1 = narrow ? 26 : 30;
    const pts = hi.map((h, i) => [step * i + step / 2, h ? y0 : y1]);
    let svg = `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${n}"><polyline points="${pts.map((q) => q.join(',')).join(' ')}"/>`;
    pts.forEach((q, i) => { svg += `<circle class="${i === pts.length - 1 ? 'part' : ''}" cx="${q[0]}" cy="${q[1]}" r="${narrow ? 4 : 4.5}"/>`; });
    m.forEach((k, i) => { svg += `<text x="${step * i + step / 2}" y="${H - 2}">${k}</text>`; });
    const type = n === 0 ? '平板' : n === 1 ? '頭高' : n === m.length ? '尾高' : '中高';
    return `<span class="pg">${svg}</svg><span class="pg-n">${type} [${n}]</span></span>`;
  }
  for (const host of $$('.pitch')) {
    const SEP = /[・、,，\/／;；\s]+/;
    const ns = (host.dataset.pitch || '').split(SEP).filter(Boolean);
    const rs = (host.dataset.reading || '').split(SEP).filter(Boolean);
    let html = '';
    for (let i = 0; i < ns.length && i < rs.length; i++) {
      const n = parseInt(ns[i], 10), m = moras(rs[i]);
      if (!isNaN(n) && m.length && n <= m.length) html += graph(n, m);
    }
    if (html) host.innerHTML = html; else host.remove();
  }

  // ---- anime clips: one at a time ---------------------------------------
  for (const film of $$('.film')) {
    const clips = $$('.clip', film);
    if (clips.length < 2) continue;
    film.classList.add('film-js');
    let at = 0;
    const count = $('.film-count', film);
    const show = (i) => {
      at = (i + clips.length) % clips.length;
      clips.forEach((c, n) => { c.hidden = n !== at; });
      count.textContent = (at + 1) + ' / ' + clips.length;
    };
    $('.film-prev', film).addEventListener('click', () => show(at - 1));
    $('.film-next', film).addEventListener('click', () => show(at + 1));
    show(0);
  }

  // ---- study: one card at a time ---------------------------------------
  const cards = $$('.study-card');
  if (cards.length) {
    document.body.classList.add('study-js');
    const count = $('#study-count');
    let at = 0;
    const fromHash = Number((location.hash.match(/^#card-(\d+)$/) || [])[1]);
    if (fromHash >= 1 && fromHash <= cards.length) at = fromHash - 1;
    function show(i, focus) {
      at = Math.max(0, Math.min(cards.length - 1, i));
      cards.forEach((c, n) => { c.hidden = n !== at; });
      count.textContent = (at + 1) + ' / ' + cards.length;
      const meterBar = $('#study-meter');
      if (meterBar) meterBar.style.width = (100 * (at + 1) / cards.length) + '%';
      $('#study-prev').disabled = at === 0;
      $('#study-next').disabled = at === cards.length - 1;
      $('.study-end').hidden = at !== cards.length - 1;
      history.replaceState(null, '', '#card-' + (at + 1));
      if (focus) cards[at].scrollIntoView({ block: 'start' });
    }
    $('#study-prev').addEventListener('click', () => show(at - 1, true));
    $('#study-next').addEventListener('click', () => show(at + 1, true));
    document.addEventListener('keydown', (e) => {
      if (e.target.closest('input, textarea, select, details[open]')) return;
      if (e.key === 'ArrowRight') show(at + 1, true);
      else if (e.key === 'ArrowLeft') show(at - 1, true);
      else if (e.key === ' ' || e.key === 'Enter') {
        const b = $('.study-under .play', cards[at]);
        if (b && e.key === ' ') { e.preventDefault(); play(b.dataset.audio); }
      }
    });
    // Swipe on touch screens.
    let x0 = null;
    document.addEventListener('touchstart', (e) => { x0 = e.touches[0].clientX; }, { passive: true });
    document.addEventListener('touchend', (e) => {
      if (x0 === null) return;
      const dx = e.changedTouches[0].clientX - x0;
      x0 = null;
      if (Math.abs(dx) > 70 && !e.target.closest('.film')) show(at + (dx < 0 ? 1 : -1), true);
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
    for (const c of children) if (c) n.append(c);
    return n;
  }

  function record(note, ok) {
    fetch('/api/latihan/answer', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      credentials: 'same-origin',
      body: JSON.stringify({ note, ok }),
    }).catch(() => {});
  }

  function prompts(q) {
    const deck = data.deck;
    switch (q.kind) {
      case 'meaning': return T('ask_meaning');
      case 'reverse': return T(deck === 'bunpou' ? 'ask_reverse_bunpou' : 'ask_reverse');
      case 'reading': return T('ask_reading');
      case 'listen': return T('ask_listen');
      default: return T('ask_blank');
    }
  }

  function next() {
    current = queue.shift();
    answered = false;
    const done = firstTry.size;
    counter.textContent = done < total ? T('progress', { i: Math.min(done + 1, total), n: total }) : T('progress', { i: total, n: total });
    meter.style.width = (100 * done / Math.max(1, total)) + '%';
    if (!current) return finish();
    render(current);
  }

  const ayumuBase = root.dataset.ayumu;
  function ayumu(mood) {
    const img = $('.quiz-card .ayumu', root);
    if (img) img.src = ayumuBase + mood + '.webp';
  }
  const SKY = document.getElementById('sky-template');

  function render(q) {
    root.replaceChildren();
    const card = el('div', { class: 'quiz-card quiz-' + q.kind });
    const sky = el('div', { class: 'sky quiz-sky' });
    if (SKY) sky.append(SKY.content.cloneNode(true));
    const inner = el('div', { class: 'quiz-sky-text' });
    inner.append(el('p', { class: 'quiz-ask' }, prompts(q)));
    if (q.tries > 0) inner.append(el('p', { class: 'quiz-again' }, T('again')));
    if (q.kind === 'listen') {
      const b = el('button', { type: 'button', class: 'play huge', 'aria-label': T('play') });
      b.addEventListener('click', () => play(q.audio));
      inner.append(b);
      setTimeout(() => play(q.audio), 150);
    } else {
      inner.append(el('div', { class: 'quiz-prompt' + (q.kind === 'reverse' ? ' is-meaning' : ''), lang: q.kind === 'reverse' ? 'id' : 'ja', html: q.prompt }));
      if (q.hint) inner.append(el('p', { class: 'quiz-hint tr', html: q.hint }));
    }
    sky.append(inner, el('img', { class: 'ayumu', src: ayumuBase + 'think.webp', alt: '' }));
    card.append(sky);
    if (q.kind === 'reading') {
      const form = el('form', { class: 'quiz-type', autocomplete: 'off' });
      const input = el('input', { type: 'text', lang: 'ja', 'aria-label': T('ask_reading'), autocapitalize: 'off', spellcheck: 'false', enterkeyhint: 'done' });
      const preview = el('p', { class: 'quiz-preview', 'aria-live': 'polite' });
      const submit = el('button', { type: 'submit', class: 'pill-button' }, T('check'));
      input.addEventListener('input', () => { preview.textContent = toKana(input.value, true); });
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        if (answered) return nextAfter();
        const typed = normalize(toKana(input.value, false));
        if (!typed) return;
        input.readOnly = true;
        judge(q, q.accept.includes(typed), q.accept[0]);
      });
      form.append(input, submit, preview);
      card.append(el('div', { class: 'quiz-body' }, form));
      root.append(card);
      input.focus();
      return;
    }
    const list = el('ol', { class: 'quiz-choices' + (q.kind === 'meaning' || q.kind === 'reverse' && data.deck === 'kotoba' ? '' : '') });
    q.choices.forEach((c, i) => {
      const b = el('button', { type: 'button', class: 'quiz-choice', 'data-i': String(i), lang: q.kind === 'meaning' ? 'id' : 'ja' },
        el('span', { class: 'quiz-n' }, String(i + 1)), el('span', { class: 'quiz-text', html: c }));
      b.addEventListener('click', () => choose(i));
      list.append(el('li', {}, b));
    });
    card.append(el('div', { class: 'quiz-body' }, list));
    root.append(card);
  }

  function choose(i) {
    if (answered || !current) return;
    const buttons = $$('.quiz-choice', root);
    buttons.forEach((b) => { b.disabled = true; });
    buttons[current.answer].classList.add('is-right');
    if (i !== current.answer) buttons[i].classList.add('is-wrong');
    judge(current, i === current.answer, null);
  }

  function judge(q, ok, expected) {
    answered = true;
    if (!firstTry.has(q.note)) {
      firstTry.set(q.note, ok);
      record(q.note, ok);
    }
    if (!ok) queue.push({ ...q, tries: q.tries + 1 }); // asked again at the end
    const info = data.cards[q.note] || {};
    ayumu(ok ? 'happy' : 'pleasant');
    $('.quiz-card', root).classList.add(ok ? 'was-right' : 'was-wrong');
    const box = el('div', { class: 'quiz-feedback ' + (ok ? 'is-right' : 'is-wrong') });
    box.append(el('p', { class: 'quiz-verdict' }, ok ? T('right') : T('wrong')));
    if (!ok && expected) box.append(el('p', { class: 'quiz-expected', lang: 'ja' }, T('answer_was', { a: expected })));
    const head = el('p', { class: 'quiz-word', lang: 'ja', html: info.head || '' });
    if (info.audio) {
      const b = el('button', { type: 'button', class: 'play', 'data-audio': info.audio, 'aria-label': T('play') });
      head.append(' ', b);
    }
    box.append(head);
    if (info.reading) box.append(el('p', { class: 'quiz-reading', lang: 'ja' }, info.reading));
    if (info.meaning) box.append(el('p', { class: 'quiz-meaning', html: info.meaning }));
    if (info.example) {
      const ex = el('div', { class: 'quiz-example' });
      const jp = el('p', { class: 'jp', lang: 'ja', html: info.example.jp });
      if (info.example.audio) jp.append(' ', el('button', { type: 'button', class: 'play', 'data-audio': info.example.audio, 'aria-label': T('play') }));
      ex.append(jp, el('p', { class: 'tr', html: info.example.tr }));
      box.append(ex);
    }
    if (!ok) box.append(el('p', { class: 'quiz-later' }, T('later')));
    const go = el('button', { type: 'button', class: 'pill-button quiz-next' }, queue.length ? T('next') : T('finish'));
    go.addEventListener('click', nextAfter);
    box.append(go);
    $('.quiz-body', root).append(box);
    if (q.kind !== 'listen' && info.audio && data.deck === 'kotoba') play(info.audio);
    go.focus({ preventScroll: true });
    box.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  }

  function nextAfter() {
    if (answered) next();
  }

  function finish() {
    root.replaceChildren();
    const right = [...firstTry.values()].filter(Boolean).length;
    const missed = [...firstTry.entries()].filter(([, ok]) => !ok).map(([n]) => n);
    const box = el('div', { class: 'quiz-card quiz-done' });
    const sky = el('div', { class: 'sky quiz-sky' });
    if (SKY) sky.append(SKY.content.cloneNode(true));
    const pct = Math.round(100 * right / Math.max(1, total));
    sky.append(el('div', { class: 'quiz-sky-text' },
      el('h2', {}, T('done')),
      el('p', { class: 'quiz-big' }, el('b', {}, String(right)), ' / ' + total),
      el('p', { class: 'quiz-score' }, T('score', { c: right, n: total }))),
      el('img', { class: 'ayumu', src: ayumuBase + (pct >= 70 ? 'happy' : 'pleasant') + '.webp', alt: '' }));
    box.append(sky);
    const body = el('div', { class: 'quiz-body' });
    box.append(body);
    if (missed.length) {
      body.append(el('h3', { class: 'label' }, T('missed')));
      const ul = el('ul', { class: 'quiz-missed' });
      for (const n of missed) {
        const c = data.cards[n] || {};
        ul.append(el('li', {}, el('span', { lang: 'ja', html: c.head || '' }), ' ', el('span', { class: 'm', html: c.meaning || '' })));
      }
      body.append(ul);
    }
    const actions = el('p', { class: 'quiz-actions' });
    const again = el('a', { class: 'pill-button', href: location.pathname }, T('retry'));
    actions.append(again, el('a', { class: 'practice-toggle', href: data.studyHref }, T('study')), el('a', { class: 'practice-toggle', href: data.listHref }, T('list')));
    body.append(actions);
    root.append(box);
    meter.style.width = '100%';
  }

  document.addEventListener('keydown', (e) => {
    if (!current) return;
    if (e.target.closest('input, details[open]')) return;
    if (!answered && /^[1-4]$/.test(e.key) && current.choices.length) choose(Number(e.key) - 1);
    else if (answered && e.key === 'Enter') { e.preventDefault(); next(); }
    else if (e.key === ' ' && current.kind === 'listen' && !answered) { e.preventDefault(); play(current.audio); }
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
  /** Converts romaji to hiragana; kana already typed stays. `live`: keep a trailing `n` (the next letter may make な…). */
  function toKana(input, live) {
    const s = input.toLowerCase();
    let out = '';
    let i = 0;
    while (i < s.length) {
      const c = s[i];
      // double consonant → っ
      if (/[bcdfghjklmpqrstvwxyz]/.test(c) && c !== 'n' && s[i + 1] === c) { out += 'っ'; i++; continue; }
      // n before a consonant (not y) → ん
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
