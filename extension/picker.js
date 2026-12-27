// showOpenFilePicker() gives a page files without any event, so it is wrapped in the page itself. guard.js asks.
(() => {
  'use strict';
  const open = window.showOpenFilePicker;
  if (!open) return;
  const ask = files => new Promise(done => {
    const id = crypto.getRandomValues(new Uint32Array(4)).join('-');
    const hear = e => {
      if (e.source !== window || e.data?.winyAnswer !== id) return;
      e.stopImmediatePropagation();
      removeEventListener('message', hear, true);
      done(e.data.ok);
    };
    addEventListener('message', hear, true);
    postMessage({ winyAsk: id, files }, '*');
  });
  window.showOpenFilePicker = async function showOpenFilePicker(...a) {
    const handles = await open.apply(window, a);
    if (await ask(await Promise.all(handles.map(h => h.getFile())))) return handles;
    throw new DOMException('The user aborted a request.', 'AbortError');
  };
})();
