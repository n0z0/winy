// Passes a question of guard.js to winy-office.exe on this PC, which ends after the answer. Nothing else leaves the page.
chrome.runtime.onMessage.addListener((question, from, reply) => {
  if (from.id !== chrome.runtime.id || typeof question !== 'string') return;
  chrome.runtime.sendNativeMessage('id.co.if.n0z0.winy', { ask: question }, answer => {
    const error = chrome.runtime.lastError?.message;
    // Winy was removed and the extension is still here: there is nobody to ask, and no office folder
    if (error && /not found/i.test(error)) reply({ look: [], refuse: [], unsure: [] });
    else reply(error ? null : answer);
  });
  return true; // the reply comes later
});
