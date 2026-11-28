/* JLPT mode exam page: saves each answer, runs the countdown, submits, and
 * switches between the two layouts (PRD 005): the whole paper, or one
 * question per screen with a numbered navigator (LyraPhi's layout).
 * The page carries no answer keys; scoring happens on the server. Without
 * JavaScript the form still works: answers are posted with the submit. */
(() => {
  'use strict';
  const form = document.getElementById('exam-form');
  if (!form) return;
  const d = form.dataset;
  const total = Number(d.total);
  const deadline = d.deadline ? Number(d.deadline) : null;
  const skew = Number(d.now) - Date.now(); // server clock minus ours
  const $ = (id) => document.getElementById(id);
  const progress = $('exam-progress');
  const timer = $('exam-timer');
  const saveState = $('exam-save');
  let closed = false;
  let submitting = false;

  // ---- answers --------------------------------------------------------
  const pending = new Map(); // question id -> choice
  let flushing = null;

  function answeredCount() {
    return new Set([...form.querySelectorAll('.answer-radio:checked')].map((i) => i.name)).size;
  }
  function updateProgress() {
    progress.textContent = answeredCount() + '/' + total;
  }
  function showSave(text, cls) {
    saveState.textContent = text;
    saveState.className = 'astra-exam-save ' + (cls || '');
  }

  async function flush(keepalive = false) {
    if (flushing) return flushing;
    if (!pending.size || closed) return;
    flushing = (async () => {
      showSave(d.textSaving, 'pending');
      for (const [qid, choice] of [...pending]) {
        try {
          const res = await fetch('/api/jlpt/' + d.session + '/answer', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ question_id: qid, choice }),
            credentials: 'same-origin',
            keepalive,
          });
          if (res.status === 409) {
            closed = true;
            showSave(d.textClosed, 'error');
            location.reload();
            return;
          }
          if (!res.ok) throw new Error(String(res.status));
          if (pending.get(qid) === choice) pending.delete(qid);
        } catch (e) {
          showSave(d.textFailed, 'error');
          setTimeout(() => flush(), 3000);
          return;
        }
      }
      showSave(d.textSaved, 'saved');
    })().finally(() => { flushing = null; if (pending.size && !closed) flush(); });
    return flushing;
  }

  // The reader's app.js also runs on this page (for its settings panel) and
  // would treat a choice as a practice answer. Answers belong to the exam:
  // take them first, at the window, and keep them from reaching app.js.
  const ours = (e) => e.target instanceof HTMLInputElement && e.target.classList.contains('answer-radio') && form.contains(e.target);
  window.addEventListener('change', (e) => {
    if (!ours(e)) return;
    e.stopPropagation();
    const input = e.target;
    pending.set(input.name, Number(input.value));
    navLink(input.closest('.question'))?.classList.add('answered');
    updateProgress();
    flush();
  }, true);
  for (const type of ['click', 'keydown', 'keyup']) {
    window.addEventListener(type, (e) => { if (ours(e)) e.stopPropagation(); }, true);
  }

  // ---- timer ----------------------------------------------------------
  const fmt = (ms) => {
    const s = Math.max(0, Math.ceil(ms / 1000));
    return Math.floor(s / 3600) + ':' + String(Math.floor(s / 60) % 60).padStart(2, '0') + ':' + String(s % 60).padStart(2, '0');
  };
  function tick() {
    if (deadline === null) {
      timer.textContent = d.textNoLimit;
      return;
    }
    const left = deadline - (Date.now() + skew);
    timer.textContent = fmt(left);
    timer.classList.toggle('low', left < 5 * 60 * 1000);
    if (left <= 0 && !submitting) {
      timer.textContent = d.textTimeup;
      finish();
    }
  }
  tick();
  setInterval(tick, 1000);

  // ---- submit ---------------------------------------------------------
  async function finish() {
    if (submitting) return;
    submitting = true;
    await Promise.race([flush(), new Promise((r) => setTimeout(r, 3000))]);
    form.submit();
  }

  const dialog = $('exam-confirm');
  function askToSubmit(e) {
    if (e) e.preventDefault();
    const left = total - answeredCount();
    const text = $('exam-confirm-text');
    text.textContent = left > 0 ? text.dataset.template.replace('{n}', left) : text.dataset.all;
    if (dialog.showModal) dialog.showModal();
    else if (confirm(text.textContent)) finish();
  }
  $('exam-submit').addEventListener('click', askToSubmit);
  for (const b of document.querySelectorAll('[data-exam-submit]')) {
    b.addEventListener('click', (e) => { closeNav(); askToSubmit(e); });
  }
  form.addEventListener('submit', (e) => { if (!submitting) askToSubmit(e); });
  $('exam-confirm-cancel').addEventListener('click', () => dialog.close());
  $('exam-confirm-ok').addEventListener('click', () => { dialog.close(); finish(); });

  // Save what is pending when the tab is hidden or closed.
  document.addEventListener('visibilitychange', () => { if (document.hidden) flush(true); });
  window.addEventListener('pagehide', () => flush(true));

  // ---- layouts --------------------------------------------------------
  // Both layouts are the same page: "focus" shows one question with its
  // もんだい heading and passage, and hides the rest. Hidden parts stay laid
  // out at full width (class astra-off, not display:none) so the reader's
  // app.js still measures option columns correctly.
  const nav = $('exam-nav');
  const questions = [...form.querySelectorAll('.paper .question')];
  const heading = (q) => {
    let e = q.previousElementSibling;
    while (e && !e.classList.contains('source-heading')) e = e.previousElementSibling;
    return e;
  };
  const items = questions.map((q) => {
    const section = q.closest('.exam-section');
    return {
      q,
      section,
      keep: [q, section, section.querySelector('.astra-section-title'), heading(q), q.dataset.passage ? $(q.dataset.passage) : null].filter(Boolean),
    };
  });
  const links = new Map([...nav.querySelectorAll('a[data-q]')].map((a) => [a.dataset.q, a]));
  function navLink(q) { return q ? links.get(q.id) : null; }
  let view = d.view === 'focus' ? 'focus' : 'paper';
  let current = 0;

  function show(index, scroll = true) {
    if (!items.length) return;
    const before = items[current];
    current = Math.max(0, Math.min(items.length - 1, index));
    const it = items[current];
    const keep = new Set(it.keep);
    for (const el of form.querySelectorAll('.paper > .exam-section, .paper > .exam-section > *')) {
      el.classList.toggle('astra-off', !keep.has(el));
    }
    // One recording for several questions: keep it playing across them.
    const playing = before && before !== it ? [...before.q.querySelectorAll('audio')].find((a) => !a.paused) : null;
    for (const a of form.querySelectorAll('audio')) if (!it.q.contains(a) && a !== playing) a.pause();
    if (playing) {
      const next = [...it.q.querySelectorAll('audio')].find((a) => a.currentSrc === playing.currentSrc || a.src === playing.src);
      if (next) {
        next.currentTime = playing.currentTime;
        next.play().catch(() => {});
      }
      playing.pause();
    }
    for (const [id, a] of links) {
      if (id === it.q.id) a.setAttribute('aria-current', 'true');
      else a.removeAttribute('aria-current');
    }
    $('exam-position').textContent = d.textPosition.replace('{n}', it.q.dataset.number || current + 1).replace('{total}', total);
    $('exam-prev').disabled = current === 0;
    $('exam-next').disabled = current === items.length - 1;
    history.replaceState(null, '', '#' + it.q.id);
    window.dispatchEvent(new Event('resize')); // the reader refits the options
    if (scroll) window.scrollTo({ top: 0, behavior: 'instant' });
  }

  /** The question at the top of the screen (paper → focus keeps your place). */
  function visibleIndex() {
    const i = items.findIndex(({ q }) => q.getBoundingClientRect().bottom > 80);
    return i < 0 ? 0 : i;
  }

  function setView(next, save) {
    if (next === 'focus' && view === 'paper') current = visibleIndex();
    view = next;
    document.body.classList.toggle('astra-focus', view === 'focus');
    for (const b of document.querySelectorAll('.astra-view-switch [data-view]')) {
      b.setAttribute('aria-pressed', String(b.dataset.view === view));
    }
    if (view === 'focus') {
      show(current);
    } else {
      closeNav();
      for (const el of form.querySelectorAll('.astra-off')) el.classList.remove('astra-off');
      window.dispatchEvent(new Event('resize'));
      items[current]?.q.scrollIntoView({ block: 'start', behavior: 'instant' });
    }
    if (save) {
      fetch('/api/jlpt/' + d.session + '/view', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ view }),
        credentials: 'same-origin',
      }).catch(() => {}); // only a preference: the page already switched
    }
  }

  function openNav() {
    nav.classList.add('open');
    $('exam-nav-open').setAttribute('aria-expanded', 'true');
    (nav.querySelector('a[aria-current]') || nav.querySelector('a'))?.focus();
  }
  function closeNav() {
    if (!nav.classList.contains('open')) return;
    nav.classList.remove('open');
    $('exam-nav-open').setAttribute('aria-expanded', 'false');
  }

  // The panel starts below the sticky exam bar (which moves up with the page header).
  const bar = document.querySelector('.astra-exam-bar');
  let placing = 0;
  function placeNav() {
    placing = 0;
    if (bar) document.body.style.setProperty('--astra-nav-top', Math.max(0, Math.round(bar.getBoundingClientRect().bottom)) + 'px');
  }
  for (const ev of ['scroll', 'resize']) window.addEventListener(ev, () => { if (!placing) placing = requestAnimationFrame(placeNav); }, { passive: true });
  placeNav();

  for (const b of document.querySelectorAll('.astra-view-switch [data-view]')) {
    b.addEventListener('click', () => { if (b.dataset.view !== view) setView(b.dataset.view, true); });
  }
  $('exam-prev').addEventListener('click', () => show(current - 1));
  $('exam-next').addEventListener('click', () => show(current + 1));
  $('exam-nav-open').addEventListener('click', () => (nav.classList.contains('open') ? closeNav() : openNav()));
  $('exam-nav-close').addEventListener('click', closeNav);
  nav.addEventListener('keydown', (e) => { if (e.key === 'Escape') { closeNav(); $('exam-nav-open').focus(); } });
  nav.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-q]');
    if (!a || view !== 'focus') return;
    e.preventDefault();
    closeNav();
    show(items.findIndex(({ q }) => q.id === a.dataset.q));
  });
  // The bar's subject links jump to the first question of that subject.
  for (const a of document.querySelectorAll('.astra-exam-bar .section-nav a')) {
    a.addEventListener('click', (e) => {
      if (view !== 'focus') return;
      e.preventDefault();
      const i = items.findIndex(({ section }) => '#' + section.id === a.getAttribute('href'));
      if (i >= 0) show(i);
    });
  }

  // Start where the link points, else at the first unanswered question.
  const fromHash = items.findIndex(({ q }) => '#' + q.id === location.hash);
  const firstOpen = items.findIndex(({ q }) => !q.querySelector('.answer-radio:checked'));
  current = fromHash >= 0 ? fromHash : Math.max(0, firstOpen);
  if (view === 'focus') show(current, false);

  updateProgress();
})();
