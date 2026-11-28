// Practice page: start an attempt, collect answers, submit for server-side
// grading, then show results and (optionally) AI explanations.
(() => {
  const root = document.querySelector('[data-unit]');
  if (!root) return;

  const unit = root.dataset.unit;
  const loggedIn = root.dataset.loggedIn === '1';
  const aiReady = root.dataset.ai === '1';
  const $ = (id) => document.getElementById(id);
  const paper = $('paper');
  const startBtn = $('start');
  const submitBtn = $('submit');
  const scored = [...paper.querySelectorAll('fieldset.q[data-scored="1"]')];

  let attemptId = null;
  let startedAt = null;
  let timer = null;

  async function api(path, body) {
    const res = await fetch(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body ?? {}),
    });
    const text = await res.text();
    if (!res.ok) throw new Error(text || res.statusText);
    return JSON.parse(text);
  }

  function setStatus(message, isError = false) {
    const el = $('status');
    el.textContent = message;
    el.classList.toggle('error', isError);
  }

  const fmt = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  const tick = () => { $('timer').textContent = fmt(Math.max(0, Math.floor(Date.now() / 1000 - startedAt))); };

  function collect() {
    const answers = {};
    paper.querySelectorAll('input[type=radio]:checked').forEach((i) => { answers[i.name] = Number(i.value); });
    return answers;
  }

  function updateProgress() {
    const done = scored.filter((fs) => fs.querySelector('input:checked')).length;
    $('progress').textContent = `${done}/${scored.length} dijawab`;
  }

  startBtn.addEventListener('click', async () => {
    startBtn.disabled = true;
    try {
      if (loggedIn) {
        const a = await api('/api/attempts', { unit });
        attemptId = a.attempt_id;
        startedAt = a.started_at;
      } else {
        startedAt = Math.floor(Date.now() / 1000);
      }
      $('startcard').hidden = true;
      $('bar').hidden = false;
      paper.hidden = false;
      tick();
      timer = setInterval(tick, 1000);
      updateProgress();
    } catch (e) {
      startBtn.disabled = false;
      alert(e.message);
    }
  });

  paper.addEventListener('change', updateProgress);

  submitBtn.addEventListener('click', async () => {
    const answers = collect();
    const missing = scored.length - scored.filter((fs) => answers[fs.dataset.qid]).length;
    if (missing > 0 && !confirm(`${missing} soal belum dijawab. Kumpulkan sekarang?`)) return;
    submitBtn.disabled = true;
    setStatus('Menilai…');
    try {
      const result = loggedIn
        ? await api(`/api/attempts/${attemptId}/submit`, { answers })
        : await api('/api/grade', { unit, answers });
      clearInterval(timer);
      showResults(result);
    } catch (e) {
      submitBtn.disabled = false;
      setStatus(e.message, true);
    }
  });

  function showResults(r) {
    paper.classList.add('graded');
    paper.querySelectorAll('input[type=radio]').forEach((i) => { i.disabled = true; });
    submitBtn.hidden = true;
    setStatus('');

    for (const it of r.items) {
      const fs = paper.querySelector(`fieldset[data-qid="${CSS.escape(it.question_id)}"]`);
      if (!fs) continue;
      fs.classList.add(it.correct ? 'is-correct' : 'is-wrong');
      fs.querySelector(`input[value="${it.key}"]`)?.closest('label')?.classList.add('is-key');
      if (it.choice && !it.correct) {
        fs.querySelector(`input[value="${it.choice}"]`)?.closest('label')?.classList.add('is-chosen-wrong');
      }
      const box = document.createElement('div');
      box.className = 'feedback';
      const verdict = document.createElement('p');
      verdict.className = 'verdict';
      verdict.textContent = it.correct
        ? 'Benar'
        : `${it.choice ? 'Salah' : 'Tidak dijawab'} · jawaban yang benar: ${it.key}`;
      box.append(verdict);
      if (it.explanation_html) {
        const ex = document.createElement('div');
        ex.className = 'explanation';
        ex.innerHTML = it.explanation_html; // trusted editorial HTML from the server
        box.append(ex);
      }
      if (aiReady && attemptId) box.append(aiWidget(it.question_id));
      fs.append(box);
    }

    const summary = $('summary');
    const pct = r.total ? Math.round((r.score * 100) / r.total) : 0;
    let note = 'Tidak disimpan karena kamu belum login.';
    if (r.ranked === true) note = 'Masuk leaderboard sebagai percobaan pertamamu.';
    if (r.ranked === false) note = 'Tersimpan di profil. Leaderboard memakai percobaan pertamamu.';
    summary.innerHTML = '';
    const score = document.createElement('p');
    score.innerHTML = `<strong>${r.score}/${r.total}</strong> (${pct}%)` +
      (r.duration_s != null ? ` · ${fmt(r.duration_s)}` : '');
    const info = document.createElement('p');
    info.textContent = note + ' ';
    const link = document.createElement('a');
    link.href = `/leaderboard/${encodeURIComponent(unit)}`;
    link.textContent = 'Lihat leaderboard';
    info.append(link);
    summary.append(score, info);
    summary.hidden = false;
    summary.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }

  function aiWidget(questionId) {
    const wrap = document.createElement('div');
    wrap.className = 'ai';
    const askBtn = document.createElement('button');
    askBtn.type = 'button';
    askBtn.textContent = 'Jelaskan dengan AI';
    const thread = document.createElement('div');
    thread.className = 'ai-thread';
    const form = document.createElement('form');
    form.className = 'ai-follow';
    form.hidden = true;
    const input = document.createElement('input');
    input.placeholder = 'Tanya lanjutan tentang soal ini…';
    input.maxLength = 1000;
    const sendBtn = document.createElement('button');
    sendBtn.textContent = 'Tanya';
    form.append(input, sendBtn);
    let lastId = null;

    async function ask(followup) {
      askBtn.disabled = true;
      sendBtn.disabled = true;
      const pending = document.createElement('p');
      pending.className = 'ai-pending';
      pending.textContent = 'Menunggu jawaban AI…';
      thread.append(pending);
      try {
        const r = await api(`/api/attempts/${attemptId}/explain`, {
          question_id: questionId,
          parent_id: lastId,
          followup,
        });
        pending.remove();
        const msg = document.createElement('div');
        msg.className = 'ai-msg';
        msg.textContent = r.text;
        thread.append(msg);
        if (r.remaining != null || r.cached) {
          const meta = document.createElement('p');
          meta.className = 'ai-meta';
          meta.textContent = r.cached ? 'Dari cache (tidak mengurangi kuota).' : `Sisa kuota hari ini: ${r.remaining}`;
          thread.append(meta);
        }
        lastId = r.id;
        askBtn.hidden = true;
        form.hidden = false;
      } catch (e) {
        pending.textContent = e.message;
        pending.classList.add('error');
        askBtn.disabled = false;
      } finally {
        sendBtn.disabled = false;
      }
    }

    askBtn.addEventListener('click', () => ask(null));
    form.addEventListener('submit', (ev) => {
      ev.preventDefault();
      const q = input.value.trim();
      if (!q) return;
      const mine = document.createElement('div');
      mine.className = 'ai-user';
      mine.textContent = q;
      thread.append(mine);
      input.value = '';
      ask(q);
    });

    wrap.append(askBtn, thread, form);
    return wrap;
  }
})();
