/* JLPT mode exam page: saves each answer, runs the countdown, submits.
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
  form.addEventListener('submit', (e) => { if (!submitting) askToSubmit(e); });
  $('exam-confirm-cancel').addEventListener('click', () => dialog.close());
  $('exam-confirm-ok').addEventListener('click', () => { dialog.close(); finish(); });

  // Save what is pending when the tab is hidden or closed.
  document.addEventListener('visibilitychange', () => { if (document.hidden) flush(true); });
  window.addEventListener('pagehide', () => flush(true));

  updateProgress();
})();
