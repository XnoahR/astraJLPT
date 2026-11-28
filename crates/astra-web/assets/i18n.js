/* AstraRust UI translation for the astraJLPT reader.
 *
 * The reader's HTML and app.js are left untouched. This script translates
 * English UI text in the live DOM using a dictionary (i18n/reader.<lang>.json):
 *   - exact matches on whitespace-normalized text nodes and UI attributes,
 *   - anchored regex patterns whose captured groups are translated again,
 *   - fallbacks that split on " · " and on sentence boundaries.
 * Question content inside `.paper` is never touched except for whitelisted
 * UI strings (feedback such as "Correct"), so popup dictionaries keep working
 * on the original Japanese text. Theme palette names and scripts are skipped.
 *
 * Works in the browser (global `AstraI18n`) and in Node (module.exports) so
 * the coverage tests run the exact same matching code.
 */
(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  else root.AstraI18n = factory();
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  const SKIP_TAGS = new Set(['SCRIPT', 'STYLE', 'TEXTAREA', 'CODE', 'PRE', 'NOSCRIPT', 'SVG']);
  const SKIP_SELECTOR = '[translate="no"], .theme-card, .theme-catalog, #quick-picks';
  const ATTRS = ['title', 'aria-label', 'placeholder', 'alt', 'aria-valuetext'];
  const BUTTON_TYPES = new Set(['button', 'submit', 'reset']);
  const MAX_DEPTH = 5;

  function compile(dict) {
    return {
      exact: dict.exact || {},
      paper: new Set(dict.paper || []),
      patterns: (dict.patterns || []).map((p) => ({ rx: new RegExp('^(?:' + p.re + ')$'), to: p.to, paper: !!p.paper })),
    };
  }

  /** Translate a normalized string; returns null when nothing applies. */
  function core(d, s, inPaper, depth) {
    if (!s || depth > MAX_DEPTH) return null;
    if (Object.prototype.hasOwnProperty.call(d.exact, s) && (!inPaper || d.paper.has(s))) return d.exact[s];
    for (const p of d.patterns) {
      if (inPaper && !p.paper) continue;
      const m = p.rx.exec(s);
      if (!m) continue;
      return p.to.replace(/\$(\d)/g, (_, i) => {
        const group = m[Number(i)] ?? '';
        return core(d, group, inPaper, depth + 1) ?? group;
      });
    }
    if (inPaper) return null;
    for (const sep of [' · ', /(?<=[.!?]) (?=[A-Z(])/]) {
      const parts = s.split(sep);
      if (parts.length < 2) continue;
      const mapped = parts.map((part) => core(d, part, false, depth + 1));
      if (mapped.some((x) => x !== null)) {
        return parts.map((part, i) => mapped[i] ?? part).join(typeof sep === 'string' ? sep : ' ');
      }
    }
    return null;
  }

  /** Translate raw text, keeping its leading/trailing whitespace. */
  function translate(d, raw, inPaper = false) {
    if (typeof raw !== 'string' || !/[A-Za-z]{2}/.test(raw)) return null;
    const normalized = raw.replace(/\s+/g, ' ').trim();
    const out = core(d, normalized, inPaper, 0);
    if (out === null || out === normalized) return null;
    return raw.match(/^\s*/)[0] + out + raw.match(/\s*$/)[0];
  }

  const HAS_LATIN = /[A-Za-z]{2}/;

  function start(dictionary) {
    const d = compile(dictionary);
    const doc = document;

    const skipped = (el) => !el || SKIP_TAGS.has(el.tagName) || (el.closest && el.closest(SKIP_SELECTOR) !== null);
    const inPaper = (el) => !!(el && el.closest && el.closest('.paper'));

    function translateText(node) {
      if (!HAS_LATIN.test(node.nodeValue)) return; // cheap exit for Japanese text
      const parent = node.parentElement;
      if (skipped(parent)) return;
      const next = translate(d, node.nodeValue, inPaper(parent));
      if (next !== null) node.nodeValue = next;
    }

    function translateAttrs(el) {
      if (skipped(el)) return;
      const paper = inPaper(el);
      for (const name of ATTRS) {
        if (paper && name === 'alt') continue; // image descriptions are content
        const value = el.getAttribute(name);
        if (value === null || !HAS_LATIN.test(value)) continue;
        const next = translate(d, value, paper);
        if (next !== null) el.setAttribute(name, next.trim());
      }
      if (el.tagName === 'INPUT' && BUTTON_TYPES.has(el.type) && el.value) {
        const next = translate(d, el.value, paper);
        if (next !== null) el.value = next.trim();
      }
    }

    function walk(rootNode) {
      if (rootNode.nodeType === Node.TEXT_NODE) return translateText(rootNode);
      if (rootNode.nodeType !== Node.ELEMENT_NODE && rootNode.nodeType !== Node.DOCUMENT_NODE) return;
      if (rootNode.nodeType === Node.ELEMENT_NODE) {
        if (skipped(rootNode)) return;
        translateAttrs(rootNode);
      }
      const walker = doc.createTreeWalker(rootNode, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
        acceptNode(n) {
          if (n.nodeType === Node.ELEMENT_NODE) {
            if (SKIP_TAGS.has(n.tagName) || n.getAttribute('translate') === 'no' || n.matches(SKIP_SELECTOR)) {
              return NodeFilter.FILTER_REJECT;
            }
          }
          return NodeFilter.FILTER_ACCEPT;
        },
      });
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (n.nodeType === Node.TEXT_NODE) translateText(n);
        else translateAttrs(n);
      }
    }

    const observer = new MutationObserver((records) => {
      for (const r of records) {
        if (r.type === 'childList') r.addedNodes.forEach(walk);
        else if (r.type === 'characterData') translateText(r.target);
        else if (r.type === 'attributes') translateAttrs(r.target);
      }
    });
    observer.observe(doc.documentElement, {
      childList: true,
      subtree: true,
      characterData: true,
      attributes: true,
      attributeFilter: ATTRS.concat(['value']),
    });
    walk(doc.documentElement);
    doc.addEventListener('DOMContentLoaded', () => walk(doc.documentElement));

    // Validation bubbles are set from script and never enter the DOM.
    const setValidity = HTMLInputElement.prototype.setCustomValidity;
    HTMLInputElement.prototype.setCustomValidity = function (message) {
      return setValidity.call(this, message ? (translate(d, message) ?? message).trim() : message);
    };
  }

  return { compile, translate, start };
});
