// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Runs at the start of every document, in an isolated world. The page's own
// scripts cannot see anything that is defined here.
(() => {
  'use strict';
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const doc = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
  const tell = (kind) => webkit.messageHandlers.queen.postMessage(kind + ':' + doc);

  const numbers = new WeakMap();
  const elements = new Map();
  let next = 1;

  const visible = (el, r) => {
    if (r.width < 1 || r.height < 1) return false;
    if (r.right <= 0 || r.bottom <= 0 || r.left >= innerWidth || r.top >= innerHeight) return false;
    return el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  const describe = (el) => {
    let number = numbers.get(el);
    if (!number) {
      number = next++;
      numbers.set(el, number);
      elements.set(number, new WeakRef(el));
    }
    const r = el.getBoundingClientRect();
    const label = el.getAttribute('aria-label') || el.innerText || el.getAttribute('value') || '';
    return {
      number, tag: el.localName, text: String(label).slice(0, 500),
      x: r.x, y: r.y, width: r.width, height: r.height, visible: visible(el, r),
    };
  };

  globalThis.__queen = Object.freeze({
    doc,
    find: (selector, max) => {
      let found;
      try { found = document.querySelectorAll(selector); } catch { return { bad: true }; }
      return { found: Array.from(found).slice(0, max).map(describe) };
    },
    info: (number) => {
      const el = elements.get(number)?.deref();
      if (!el?.isConnected) { elements.delete(number); return null; }
      return describe(el);
    },
    at: (x, y) => {
      const el = document.elementFromPoint(x, y);
      return el ? describe(el) : null;
    },
  });

  // A page can send fake events, so only events from the engine count.
  addEventListener('pageshow', (e) => { if (e.isTrusted && e.persisted) tell('here'); });
  addEventListener('pagehide', (e) => { if (e.isTrusted) tell('gone'); });
  tell('here');
})();
