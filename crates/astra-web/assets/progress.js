/* Progress sync between the reader's localStorage and the account.
 *
 * Loaded synchronously in <head>, only on paper pages and only for logged-in
 * users, so it runs before the reader's app.js reads its records. The server
 * embeds its copy of this paper's progress in window.AstraRust.progress.
 *
 * Conflicts are about answers. The reader also stores the scroll position and
 * the timer in these records; those are synced but never decide a conflict.
 *
 * On load:  server answers changed only -> write the server copy locally
 *           local answers changed only  -> send them
 *           both changed                -> the most recent answer change wins;
 *                                          the other version is kept in the
 *                                          server's history
 *           only position/timer changed -> send them
 * Afterwards local changes are sent a few seconds after they happen and when
 * the page is hidden. Data synced by another account in this browser is
 * replaced, never sent to the current account. If the visitor turned saving
 * off in the reader settings, nothing is synced.
 */
(() => {
  'use strict';
  const cfg = window.AstraRust;
  const P = cfg && cfg.progress;
  if (!P || !cfg.user) return;

  const PREFIX = 'astraJLPT:web:v1:';
  const KEYS = { paper: PREFIX + 'paper2:' + P.storage, timer: PREFIX + 'timer2:' + P.storage };
  const STATE_KEY = 'astraRust:progress:v1:' + P.unit;
  const ENDPOINT = '/api/progress/' + encodeURIComponent(P.unit);
  const PUSH_DELAY_MS = 5000;
  const POLL_MS = 2000;

  let store;
  try {
    store = window.localStorage;
    store.getItem(STATE_KEY);
  } catch (_) {
    return; // storage blocked: the reader works without saving too
  }

  const parse = (raw) => {
    try { return raw === null || raw === undefined ? null : JSON.parse(raw); } catch (_) { return null; }
  };
  const prefs = parse(store.getItem(PREFIX + 'preferences'));
  if (prefs && prefs.remember === false) return;

  const hash = (s) => {
    let h = 0x811c9dc5;
    for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193); }
    return (h >>> 0).toString(36) + ':' + s.length;
  };
  const readLocal = () => ({ paper: store.getItem(KEYS.paper), timer: store.getItem(KEYS.timer) });
  const digest = (r) => hash((r.paper ?? '') + '\u0000' + (r.timer ?? ''));
  const answersDigest = (r) => {
    const paper = parse(r.paper);
    return hash(JSON.stringify(paper && paper.answers ? paper.answers : null));
  };
  const isEmpty = (r) => r.paper === null && r.timer === null;
  const hasAnswers = (r) => {
    const paper = parse(r.paper);
    return !!(paper && paper.answers && Object.keys(paper.answers).length);
  };
  const writeLocal = (r) => {
    for (const k of ['paper', 'timer']) {
      if (r[k] === null) store.removeItem(KEYS[k]);
      else store.setItem(KEYS[k], r[k]);
    }
  };
  /** Every local answer is also on the server (same choice): adopting the server loses nothing. */
  const containedIn = (mine, theirs) => {
    const a = (parse(mine.paper) || {}).answers || {};
    const b = (parse(theirs.paper) || {}).answers || {};
    return Object.entries(a).every(([id, rec]) => b[id] && rec && b[id].selected === rec.selected);
  };
  const announce = (status) => document.dispatchEvent(new CustomEvent('astra:sync', { detail: status }));

  const server = P.server
    ? {
        at: P.server.updatedAt,
        raw: {
          paper: P.server.paper === null ? null : JSON.stringify(P.server.paper),
          timer: P.server.timer === null ? null : JSON.stringify(P.server.timer),
        },
      }
    : null;

  let state = parse(store.getItem(STATE_KEY));
  const local = readLocal();
  const archives = [];
  let dirty = false;

  try {
    if (state && state.user !== cfg.user.id) {
      writeLocal(server ? server.raw : { paper: null, timer: null });
      state = null;
    } else if (server !== null && !hasAnswers(local) && hasAnswers(server.raw)) {
      // This browser holds no answers (new device, or "forget all saved data")
      // while the account does: restore them instead of saving an empty record.
      writeLocal(server.raw);
    } else {
      // Identical answers on the server are not a conflict: the previous page's
      // last save (sent while closing) arrived, only its response was lost.
      const sameAsServer = server !== null && answersDigest(local) === answersDigest(server.raw);
      const answersChanged = !isEmpty(local) && !sameAsServer && (!state || answersDigest(local) !== state.answers);
      const otherChanged = !isEmpty(local) && (!state || digest(local) !== state.hash);
      const serverChanged = server !== null && (!state || server.at > state.serverAt);
      if (serverChanged && !answersChanged) {
        writeLocal(server.raw);
      } else if (!serverChanged && (answersChanged || otherChanged)) {
        dirty = true;
      } else if (answersChanged && serverChanged) {
        const localAt = state ? state.localAt || 0 : 0;
        if (localAt > server.at) {
          dirty = true; // the server archives its own version when it is replaced
        } else {
          if (!containedIn(local, server.raw)) archives.push({ raw: local, reason: state ? 'conflict' : 'import' });
          writeLocal(server.raw);
        }
      }
    }
  } catch (e) {
    console.warn('AstraRust: cannot restore progress', e);
  }

  const previous = state;
  state = {
    user: cfg.user.id,
    hash: dirty ? (previous ? previous.hash : null) : digest(readLocal()),
    answers: dirty ? (previous ? previous.answers : null) : answersDigest(readLocal()),
    // While local changes are unsent, keep the server version we last synced
    // with as the base: the server then archives the version we replace.
    serverAt: dirty ? (previous ? previous.serverAt : 0) : server ? server.at : previous ? previous.serverAt : 0,
    localAt: previous ? previous.localAt || 0 : 0,
  };
  if (dirty && !state.localAt) state.localAt = Date.now();
  const saveState = () => {
    try { store.setItem(STATE_KEY, JSON.stringify(state)); } catch (_) {}
  };
  saveState();

  async function send(body, keepalive = false) {
    const res = await fetch(ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
      credentials: 'same-origin',
      keepalive,
    });
    if (res.status === 409) return { conflict: (await res.json()).server };
    if (!res.ok) throw new Error(res.status + ' ' + (await res.text()));
    return res.json();
  }

  /** Another device's newer version won: keep ours in history, show theirs. */
  async function adopt(serverCopy, mine) {
    const theirs = { paper: serverCopy.paper === null ? null : JSON.stringify(serverCopy.paper), timer: null };
    // Archive only answers the server copy does not already contain.
    if (answersDigest(mine) !== state.answers && !containedIn(mine, theirs)) {
      try {
        await send({ kind: 'archive', reason: 'conflict', paper: parse(mine.paper), timer: parse(mine.timer) });
      } catch (e) {
        console.warn('AstraRust: cannot archive the replaced progress', e);
      }
    }
    const raw = {
      paper: serverCopy.paper === null ? null : JSON.stringify(serverCopy.paper),
      timer: serverCopy.timer === null ? null : JSON.stringify(serverCopy.timer),
    };
    writeLocal(raw);
    state.serverAt = serverCopy.updatedAt;
    state.hash = digest(raw);
    state.answers = answersDigest(raw);
    lastSeen = state.hash;
    lastAnswers = state.answers;
    saveState();
    // The reader reloads its answers on storage events for its record (normally sent by other tabs).
    window.dispatchEvent(new StorageEvent('storage', { key: KEYS.paper, storageArea: store }));
  }

  let pushTimer = 0;
  let inflight = null; // promise of the request in progress
  let lastSeen = digest(readLocal());
  let lastAnswers = answersDigest(readLocal());

  function push(keepalive = false) {
    clearTimeout(pushTimer);
    pushTimer = 0;
    if (inflight) return inflight;
    if (!dirty) return Promise.resolve();
    inflight = pushNow(keepalive);
    return inflight;
  }

  async function pushNow(keepalive) {
    announce('pending');
    const r = readLocal();
    const d = digest(r);
    try {
      const out = await send({
        kind: 'current',
        paper: parse(r.paper),
        timer: parse(r.timer),
        base: state.serverAt || null,
        answersChanged: answersDigest(r) !== state.answers,
        changedAt: state.localAt || null,
      }, keepalive);
      if (out.conflict) {
        await adopt(out.conflict, r);
        dirty = false;
      } else {
        state.serverAt = out.updatedAt;
        state.hash = d;
        state.answers = answersDigest(r);
        saveState();
        dirty = digest(readLocal()) !== d;
      }
      announce('saved');
    } catch (e) {
      console.warn('AstraRust: progress sync failed', e);
      announce('error');
    } finally {
      inflight = null;
      if (dirty) schedule();
    }
  }

  function schedule() {
    if (!pushTimer) pushTimer = setTimeout(push, PUSH_DELAY_MS);
  }

  function check() {
    const r = readLocal();
    const d = digest(r);
    if (d === lastSeen) return;
    lastSeen = d;
    // "forget all saved data" empties this browser only; it does not erase the account.
    if (isEmpty(r) || d === state.hash) return;
    dirty = true;
    const a = answersDigest(r);
    if (a !== lastAnswers) {
      lastAnswers = a;
      state.localAt = Date.now(); // only answer changes count for conflicts
    }
    saveState();
    schedule();
  }

  async function flushArchives() {
    while (archives.length) {
      const a = archives.shift();
      try {
        await send({ kind: 'archive', reason: a.reason, paper: parse(a.raw.paper), timer: parse(a.raw.timer) });
      } catch (e) {
        console.warn('AstraRust: cannot archive the replaced progress', e);
      }
    }
  }

  // Lets other AstraRust scripts wait for pending changes (e.g. before opening the progress page).
  window.AstraRustSync = {
    flush() {
      check();
      return dirty ? push() : Promise.resolve();
    },
  };

  window.addEventListener('load', () => {
    flushArchives();
    if (dirty) push();
    else announce('saved');
    setInterval(check, POLL_MS);
  });
  window.addEventListener('storage', (e) => {
    if (e.key === KEYS.paper || e.key === KEYS.timer) check();
  });
  const flush = () => {
    check();
    if (dirty) push(true);
  };
  window.addEventListener('pagehide', flush);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) flush();
  });
})();
