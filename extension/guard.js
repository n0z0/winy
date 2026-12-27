// Holds a file back from the page until Winy has said whether it is an office document. For files that are chosen, dropped or pasted.
// The page's own code sees the event only afterwards, and not at all when the answer is no.
'use strict';
const PARTS = 16, PART = 4096; // as in common/src/office_check/copy.rs

const hex = b => Array.from(new Uint8Array(b), x => x.toString(16).padStart(2, '0')).join('');

async function content(file) {
  const at = file.size <= PARTS * PART ? [[0, file.size]] : Array.from({ length: PARTS }, (_, i) => {
    const from = Number(BigInt(file.size - PART) * BigInt(i) / BigInt(PARTS - 1));
    return [from, from + PART];
  });
  return (await Promise.all(at.map(([a, b]) => file.slice(a, b).arrayBuffer()))).map(hex).join('');
}

// a frame without an address of its own belongs to the page around it
const page = () => /^https?:/.test(location.href) ? location.href : location.ancestorOrigins?.[0] ?? location.origin;

const ask = async (what, lines) => {
  const answer = await chrome.runtime.sendMessage(`${what}\t${page()}\n${lines.join('\n')}`);
  if (!answer) throw new Error('no answer');
  return answer;
};

// true: the files may go
async function may(files) {
  if (!files.length) return true;
  try {
    const { look } = await ask('sizes', files.map(f => `${f.size}\t`));
    if (!look.length) return true;
    const a = await ask('look', await Promise.all(look.map(async i => `${files[i].size}\t${await content(files[i])}`)));
    if (a.refuse.length) {
      show(files[look[a.refuse[0]]].name, a.refused);
      return false;
    }
    return !a.unsure.length || await show(files[look[a.unsure[0]]].name, a.warning, a.upload, a.cancel);
  } catch {
    // Winy is there but does not answer: a warning, and the person decides
    const t = k => chrome.i18n?.getMessage(k) || k;
    return show(files[0].name, t('silent'), t('upload'), t('cancel'));
  }
}

// A note at the top of the page, which the page's own style cannot change. With `yes` it is a question.
let note;
function show(name, text, yes, no) {
  note?.remove();
  const host = note = document.createElement('div');
  host.style.cssText = 'all:initial;position:fixed;top:16px;left:50%;transform:translateX(-50%);z-index:2147483647';
  const root = host.attachShadow({ mode: 'closed' });
  const box = document.createElement('div');
  box.setAttribute('role', 'alert');
  box.style.cssText = 'font:14px/1.5 "Segoe UI",sans-serif;color:#fff;background:#1f2933;border-left:4px solid #0f766e;border-radius:6px;box-shadow:0 6px 24px #0008;padding:14px 18px;max-width:440px';
  const line = (s, css) => box.appendChild(Object.assign(document.createElement('div'), { textContent: s })).style.cssText = css;
  line(name, 'font-weight:600;overflow-wrap:anywhere');
  line(text, 'margin-top:2px');
  root.append(box);
  document.documentElement.append(host);
  if (!yes) {
    setTimeout(() => host.remove(), 12000);
    return false;
  }
  return new Promise(done => {
    for (const [label, answer] of [[yes, true], [no, false]]) {
      const b = box.appendChild(Object.assign(document.createElement('button'), { textContent: label }));
      b.style.cssText = `font:inherit;color:#fff;background:${answer ? '#3b4754' : '#0f766e'};border:0;border-radius:4px;padding:6px 16px;margin:10px 8px 0 0;cursor:pointer`;
      b.onclick = e => { if (e.isTrusted) { host.remove(); done(answer); } };
    }
  });
}

const chooser = t => t instanceof HTMLInputElement && t.type === 'file';

for (const type of ['input', 'change']) {
  addEventListener(type, async e => {
    const box = e.composedPath()[0];
    if (!e.isTrusted || !chooser(box) || !box.files.length) return;
    e.stopImmediatePropagation();
    if (type === 'input') return; // "change" follows at once, for the same files
    const files = [...box.files];
    if (await may(files)) {
      box.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
      box.dispatchEvent(new Event('change', { bubbles: true }));
    } else {
      box.value = '';
    }
  }, true);
}

// every file in a dropped folder
async function inside(entry) {
  if (entry.isFile) return [await new Promise((ok, no) => entry.file(ok, no))];
  const reader = entry.createReader(), all = [];
  for (;;) {
    const some = await new Promise((ok, no) => reader.readEntries(ok, no));
    if (!some.length) return all;
    for (const e of some) all.push(...await inside(e));
  }
}

let checked = 0; // until when a folder that was looked at may be dropped again: a page's script cannot be handed a folder
addEventListener('drop', async e => {
  const data = e.dataTransfer, to = e.composedPath()[0];
  if (!e.isTrusted || !data?.files.length) return;
  if (chooser(to)) return e.stopImmediatePropagation(); // the browser puts them in, then "change" comes
  const folders = [...data.items].map(i => i.webkitGetAsEntry?.()).filter(x => x?.isDirectory);
  if (folders.length && Date.now() < checked) return void (checked = 0);
  e.stopImmediatePropagation();
  e.preventDefault();
  const files = [...data.files];
  if (folders.length) {
    const all = (await Promise.all([...folders.map(inside)])).flat().concat(files.filter(f => !folders.some(d => d.name === f.name)));
    if (await may(all)) {
      checked = Date.now() + 30000;
      show(folders[0].name, chrome.i18n.getMessage('again'));
    }
    return;
  }
  if (!await may(files)) return;
  const { clientX, clientY, screenX, screenY, ctrlKey, shiftKey, altKey } = e;
  to.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, composed: true, dataTransfer: carry(files), clientX, clientY, screenX, screenY, ctrlKey, shiftKey, altKey }));
}, true);

function carry(files) {
  const d = new DataTransfer();
  files.forEach(f => d.items.add(f));
  return d;
}

addEventListener('paste', async e => {
  const files = [...e.clipboardData?.files ?? []], to = e.composedPath()[0];
  if (!e.isTrusted || !files.length) return;
  e.stopImmediatePropagation();
  e.preventDefault();
  if (await may(files)) to.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, composed: true, clipboardData: carry(files) }));
}, true);

// from picker.js
addEventListener('message', async e => {
  const m = e.data;
  if (e.source !== window || !m || typeof m.winyAsk !== 'string' || !Array.isArray(m.files)) return;
  e.stopImmediatePropagation();
  postMessage({ winyAnswer: m.winyAsk, ok: await may(m.files.filter(f => f instanceof File)) }, '*');
}, true);
