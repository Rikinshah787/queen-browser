// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Runs in the isolated world, where the page's own scripts cannot see or change it.
// It finds the things on a page that can be used, and finds each one again later.
globalThis[Symbol.for('hands')] ??= (() => {
  'use strict';
  // A page can put an image named `body` in the place of `document.body`. Functions that
  // are taken from the prototype do not fall for that.
  const getter = (type, name) => {
    const get = Object.getOwnPropertyDescriptor(type.prototype, name).get;
    return (object) => get.call(object);
  };
  const ofRoot = (name) => (root, ...args) =>
    (root === document ? Document : ShadowRoot).prototype[name].apply(root, args);
  const [query, byId, topAt] = ['querySelectorAll', 'getElementById', 'elementFromPoint'].map(ofRoot);
  const active = (root) => root === document ? getter(Document, 'activeElement')(root) : root.activeElement;
  const hasFocus = Document.prototype.hasFocus.bind(document);
  const parent = getter(Node, 'parentElement');
  const children = getter(Element, 'children');
  const shadow = getter(Element, 'shadowRoot');
  const attribute = (el, name) => Element.prototype.getAttribute.call(el, name) ?? '';
  const matches = (el, selector) => Element.prototype.matches.call(el, selector);

  const ROLES = ['button', 'link', 'checkbox', 'switch', 'radio', 'tab', 'menuitem', 'option', 'textbox', 'searchbox'];
  const CONTROLS = ['a[href]', 'button', 'input', 'textarea', 'select', 'summary', '[contenteditable]', '[onclick]',
    ...ROLES.map((role) => `[role=${role}]`)].map((selector) => `${selector}:not(form)`).join();

  // Wide, bold or circled letters become plain ones, so that our list of words finds them.
  const line = (text, max) =>
    String(text ?? '').slice(0, 2000).normalize('NFKC').replace(/\s+/g, ' ').trim().slice(0, max);

  // The document, and the inner part of each web component: a tree of its own.
  const roots = (root = document) => [root, ...Array.from(query(root, '*'))
    .flatMap((el) => shadow(el) ? roots(shadow(el)) : [])];
  const inRoot = (el) => Node.prototype.getRootNode.call(el);
  const hostOf = (el) => inRoot(el) instanceof ShadowRoot ? inRoot(el).host : undefined;
  // The things that can be used, in the order of the page.
  const controls = (root = document) => Array.from(query(root, '*')).flatMap((el) =>
    [...(matches(el, CONTROLS) ? [el] : []), ...(shadow(el) ? controls(shadow(el)) : [])]);
  const text = () => roots().flatMap((root) => root === document ? [query(root, 'body')[0]]
    : Array.from(root.children).filter((el) => el.checkVisibility()))
    .map((el) => el?.innerText ?? '').join('\n').slice(0, 200000);
  const isInput = (el) => ['input', 'select', 'textarea'].includes(el.localName);
  const isEditor = (el) => el.isContentEditable && el.hasAttribute('contenteditable');

  const kind = (el) => {
    const role = attribute(el, 'role');
    if (el.localName === 'select') return 'list';
    if (el.localName === 'input') {
      if (el.type === 'file') return 'files';
      if (['checkbox', 'radio'].includes(el.type)) return 'choice';
      return ['submit', 'button', 'reset', 'image'].includes(el.type) ? 'button' : 'field';
    }
    if (el.localName === 'textarea' || isEditor(el) || ['textbox', 'searchbox'].includes(role)) return 'field';
    if (['checkbox', 'switch', 'radio'].includes(role)) return 'choice';
    // A link counts as one only if it leads to another page. With `#` it can do anything.
    const leads = /^https?:$/.test(el.protocol) && el.href.split('#')[0] !== location.href.split('#')[0];
    return el.localName === 'a' && role !== 'button' && leads ? 'link' : 'button';
  };

  // Every name counts, the visible one and the others, so that none can hide another.
  const name = (el, kind) => {
    const own = kind === 'field' && !isInput(el) ? []
      : !isInput(el) ? [el.innerText]
      : kind === 'button' ? [el.value || el.type]
      : [...(el.labels ?? [])].map((label) => label.innerText);
    const ids = attribute(el, 'aria-labelledby').split(/\s+/).filter(Boolean);
    const names = [
      ...own, attribute(el, 'aria-label'), ...ids.map((id) => byId(inRoot(el), id)?.innerText),
      el.placeholder, el.title, el.alt, ...Array.from(el.querySelectorAll('img[alt]'), (img) => img.alt),
    ].map((name) => line(name, 200)).filter(Boolean);
    const different = names.filter((a, i) =>
      !names.some((b, j) => b.includes(a) && (b.length > a.length || j < i)));
    return different.join(' / ') || (isInput(el) ? line(el.name || el.id, 60) : '');
  };

  // Ten links named `Details` are told apart by the row that each one is in.
  const around = (el) => {
    const own = line(el.innerText, 200);
    const above = (el) => parent(el) ?? hostOf(el);
    for (let up = above(el), i = 0; up && up.localName !== 'body' && i < 5; up = above(up), i++) {
      const words = line(up.innerText, 200);
      if (words.length > own.length + 2) return words.slice(0, 100);
    }
    return '';
  };

  // The button that Enter presses in a form.
  const submitter = (el) => el.form && Array.from(query(inRoot(el), 'button, input[type=submit], input[type=image]'))
    .find((button) => button.form === el.form && button.type !== 'button' && button.type !== 'reset');

  const read = (el, isTwin) => {
    const what = kind(el);
    const own = name(el, what);
    const enter = ['field', 'list'].includes(what) ? submitter(el) : undefined;
    const target = what === 'link' ? el.href : !el.form ? ''
      : URL.parse(attribute(enter ?? el, 'formaction') || attribute(el.form, 'action'), el.baseURI)?.href ?? '';
    const search = el.type === 'search' || attribute(el, 'role') === 'searchbox';
    const hint = [el.type === 'password' ? 'password' : search ? 'search' : '', attribute(el, 'autocomplete'),
      attribute(el, 'name'), el.id, el.hasAttribute('download') ? 'download' : ''];
    // `Yes` says nothing without the words around it.
    return { kind: what, name: own, near: isTwin || own.length < 4 ? around(el) : '', target,
      hint: line(hint.join(' '), 200), enter: enter ? name(enter, 'button') || '?' : '' };
  };

  const state = (el, kind) => {
    if (kind === 'field') return el.type === 'password' ? '' : line(el.value ?? el.innerText, 100);
    if (kind === 'choice') return el.checked ?? attribute(el, 'aria-checked') === 'true' ? 'on' : 'off';
    if (kind === 'list') {
      return Array.from(el.options).slice(0, 30)
        .map((option) => line(option.label, 40) + (option.selected ? ' (chosen)' : '')).join(', ');
    }
    return '';
  };

  const inPage = (el) => {
    const r = el.getBoundingClientRect();
    return r.width >= 1 && r.height >= 1 && r.right + scrollX > 0 && r.bottom + scrollY > 0
      && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  // Many check boxes are hidden behind a label that looks better.
  const spot = (el) => el.matches(':disabled') ? undefined
    : inPage(el) ? el : isInput(el) ? [...(el.labels ?? [])].find(inPage) : undefined;
  const onScreen = (el) => {
    const r = el.getBoundingClientRect();
    return r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
  };

  // True if a click on `top` is a click on `el`, and not on another link or button in it.
  const hits = (top, el, place) => {
    if (!top || !place.contains(top)) return false;
    if (kind(el) === 'field') return true;
    const nearest = top.closest(CONTROLS);
    return nearest === el || (place === el ? line(nearest?.innerText, 200) === line(el.innerText, 200)
      : !place.contains(nearest) && place.control === el);
  };

  // Rows, cards and list items: neighbours that are made alike and have numbers in them.
  // `uses` says which of the things in `found` are in the row.
  const LISTS = 'ul, ol, tbody, table, div, section, main, form';
  const rows = (found) => {
    const result = [];
    let group = 0;
    for (const list of roots().flatMap((root) => Array.from(query(root, LISTS)))) {
      const alike = new Map();
      for (const el of children(list)) {
        const key = `${el.localName} ${attribute(el, 'class').trim().split(/\s+/)[0]}`;
        alike.set(key, [...(alike.get(key) ?? []), el]);
      }
      for (const same of alike.values()) {
        const good = same.filter((el) =>
          el.textContent.length < 3000 && /\d/.test(el.textContent) && inPage(el));
        if (good.length < 2 || result.length > 300) continue;
        group += 1;
        for (const el of good) {
          const uses = found.flatMap((other, i) => el.contains(other) ? [i] : []);
          // The narrow space in `1 299 €` stays, because it is a part of the number.
          const text = el.innerText.replace(/[^\S\u00a0\u202f]+/g, ' ').trim().slice(0, 300);
          result.push({ group, text, uses });
        }
      }
    }
    return result;
  };

  // The point where a person would press, or what is in front of it.
  const reach = (el, place) => {
    place.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
    const r = Array.from(place.getClientRects()).find((r) => r.width >= 1 && r.height >= 1) ?? place.getBoundingClientRect();
    let top;
    for (const part of [0.5, 0.2, 0.8]) {
      const [x, y] = [r.x + r.width * part, r.y + r.height / 2];
      top = topAt(document, x, y);
      for (let next = top, i = 0; next && i < 20; i++) {
        if (hits(next, el, place)) return { x, y };
        next = shadow(next) && topAt(shadow(next), x, y);
      }
    }
    return { by: line(top?.innerText || top?.id || top?.localName, 80) };
  };

  // A page that is not in front gets no focus events from the browser. Many fields show
  // their suggestions only after one.
  const focus = (el) => {
    el.focus({ preventScroll: true });
    if (hasFocus()) return;
    el.dispatchEvent(new FocusEvent('focus'));
    el.dispatchEvent(new FocusEvent('focusin', { bubbles: true, composed: true }));
  };

  // The events of a mouse, for exactly this element. Some menus open on the first one.
  const click = (el, x = 0, y = 0) => {
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) {
      const Type = type.startsWith('pointer') ? PointerEvent : MouseEvent;
      const goesOn = el.dispatchEvent(new Type(type, {
        bubbles: true, cancelable: true, composed: true, view: window, detail: 1, clientX: x, clientY: y,
        buttons: type.endsWith('down') ? 1 : 0, pointerId: 1, pointerType: 'mouse', isPrimary: true,
      }));
      if (goesOn && type === 'mousedown') focus(el);
    }
  };

  let mark = 0;
  let seen = [];

  // The same element with the same facts as before, or nothing.
  const find = (asked, id) => {
    const old = asked === mark ? seen[id] : undefined;
    if (!old) return undefined;
    const same = (el) => JSON.stringify(read(el, old.isTwin)) === old.facts;
    const el = old.ref.deref();
    if (el?.isConnected) return same(el) ? el : undefined;
    // Some pages draw everything again after each change. One exact copy is the same thing.
    const copies = controls().filter((el) => spot(el) && same(el));
    return copies.length === 1 ? copies[0] : undefined;
  };

  return Object.freeze({
    look: (max) => {
      // Fields come always, because one for a password changes the rules for the whole page.
      const found = controls().filter(spot)
        .filter((el, i) => i < max || ['field', 'list'].includes(kind(el))).slice(0, 2 * max);
      const names = found.map((el) => name(el, kind(el)));
      const elements = found.map((el, i) => {
        const isTwin = names.indexOf(names[i]) !== names.lastIndexOf(names[i]);
        return { el, isTwin, facts: read(el, isTwin) };
      });
      mark += 1;
      seen = elements.map(({ el, isTwin, facts }) => ({ ref: new WeakRef(el), isTwin, facts: JSON.stringify(facts) }));
      return {
        mark,
        elements: elements.map(({ el, facts }) => ({ ...facts, state: state(el, facts.kind),
          required: el.required === true, shown: onScreen(spot(el)) })),
        rows: rows(found),
        text: text(),
        // Card fields are often in a frame of the company that takes the money.
        frames: roots().flatMap((root) => Array.from(query(root, 'iframe'))).filter(inPage).slice(0, 100)
          .map((el) => line([el.title, el.name, el.src.split('?')[0]].join(' '), 300)),
      };
    },

    // The next three act on exactly the element that was looked at. The page cannot run
    // anything between the check and the first event, and the pointer, the focus and frames
    // of other sites play no part.
    press: (asked, id) => {
      const el = find(asked, id);
      const place = el && spot(el);
      if (!place) return 'changed';
      const { x, y, by } = reach(el, place);
      // What is in front of a link does not matter, because we know where it leads.
      if (by !== undefined && kind(el) !== 'link') return { by };
      click(place, x, y);
      return 'done';
    },

    write: async (asked, id, value) => {
      const el = find(asked, id);
      if (!el || !spot(el)) return 'changed';
      if (el.readOnly) return 'refused';
      focus(el);
      if (isInput(el)) {
        if (el.localName === 'select') {
          const wanted = line(value, 200).toLowerCase();
          const options = Array.from(el.options, (option) => line(option.label, 200).toLowerCase());
          const index = [options.indexOf(wanted), options.findIndex((o) => o && o.includes(wanted))].find((i) => i >= 0);
          if (index === undefined || !wanted) return 'refused';
          el.selectedIndex = index;
        } else {
          el.value = el.maxLength >= 0 ? value.slice(0, el.maxLength) : value;
          if (value && !el.value) return 'refused';
        }
        el.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, inputType: 'insertText', data: value }));
        el.dispatchEvent(new Event('change', { bubbles: true }));
      } else {
        getSelection().selectAllChildren(el);
        if (!el.isContentEditable || !el.contains(active(inRoot(el)))) return 'refused';
        Document.prototype.execCommand.call(document, value ? 'insertText' : 'delete', false, value);
      }
      // Some pages draw the field again a moment later, or take the text out again.
      await new Promise((done) => setTimeout(done));
      return value && el.isConnected && !line(el.value ?? el.innerText, 100) ? 'refused' : 'done';
    },

    // Enter in this field. If the page does nothing with the key, that presses the button of
    // the form, which was named in the question.
    enter: (asked, id) => {
      const el = find(asked, id);
      if (!el || !spot(el)) return 'changed';
      const [form, button] = [el.form, submitter(el)];
      const key = (type) => el.dispatchEvent(new KeyboardEvent(type, {
        key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true, composed: true,
      }));
      if (key('keydown') && key('keypress') && form) {
        const isAlone = () => Array.from(query(inRoot(el), 'input'))
          .filter((other) => other.form === form && other.type !== 'hidden' && kind(other) === 'field').length === 1;
        if (button) click(button);
        else if (isAlone()) HTMLFormElement.prototype.requestSubmit.call(form);
      }
      key('keyup');
      return 'done';
    },

    scroll: (down) => {
      const before = scrollY;
      scrollBy({ top: innerHeight * (down ? 0.85 : -0.85), behavior: 'instant' });
      return scrollY !== before;
    },

    // Short text that changes when the page does.
    print: () => {
      const now = text();
      let sum = 0;
      for (let i = 0; i < now.length; i++) sum = (sum * 31 + now.charCodeAt(i)) | 0;
      return [now.length, sum, location.href].join(' ');
    },
  });
})();
const hands = globalThis[Symbol.for('hands')];
