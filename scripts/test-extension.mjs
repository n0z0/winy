// Winy's extension in a real Edge or Chrome, with the real winy-office.exe: node scripts/test-extension.mjs <Chrome|Edge> <browser.exe>
// <winy-office.exe> <office document> <own folder> <port>. Called by test-extension.ps1, which sets up the office folder.
// It writes to HKCU and starts a browser with a profile of its own: for a machine that is thrown away. On Linux it takes a script for the .exe.
import { spawn, execFileSync } from "node:child_process";
import http from "node:http";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const [name, browser, office, document_, own, port] = process.argv.slice(2);
const extension = resolve(dirname(fileURLToPath(import.meta.url)), "../extension");
const windows = process.platform === "win32", HOST = "id.co.if.n0z0.winy";
const dir = mkdtempSync(join(tmpdir(), "winy-ext-")), profile = join(dir, "profile"), key = `HKCU\\SOFTWARE\\${name === "Edge" ? "Microsoft\\Edge" : "Google\\Chrome"}\\NativeMessagingHosts\\${HOST}`;

// the files: an own one, a copy of the document under another name, one that differs in its first byte only
mkdirSync(own, { recursive: true });
const at = f => join(own, f), content = readFileSync(document_);
writeFileSync(at("foto.txt"), "foto keluarga");
copyFileSync(document_, at("salinan.pdf"));
writeFileSync(at("beda.pdf"), Buffer.concat([Buffer.from([content[0] ^ 1]), content.subarray(1)]));
mkdirSync(at("map"), { recursive: true });
writeFileSync(join(at("map"), "foto.txt"), "foto keluarga");

const log = [];
const page = `<title>probe</title><input type=file id=f multiple><div id=z style="width:400px;height:300px">drop</div><script>
const say = s => fetch('/js?' + encodeURIComponent(s)), read = async (k, l) => say(k + ' ' + (await Promise.all([...l].map(async x => x.name + ':' + (await x.arrayBuffer()).byteLength))).join(','));
f.oninput = () => say('input'); f.onchange = () => f.files.length ? read('GOT', f.files) : say('nothing');
z.ondragover = e => e.preventDefault(); z.ondrop = e => { e.preventDefault(); read('GOT', e.dataTransfer.files); };
document.onpaste = e => read('GOT', e.clipboardData.files);
const pick = () => showOpenFilePicker().then(async h => read('GOT', await Promise.all(h.map(x => x.getFile()))), e => say('nothing ' + e.name));</script>`;
http.createServer((q, r) => { if (q.url.startsWith("/js?")) log.push(decodeURIComponent(q.url.slice(4))); r.setHeader("content-type", "text/html"); r.end(q.url === "/" ? page : ""); }).listen(+port);

const p = spawn(browser, ["--headless=new", "--no-first-run", "--disable-gpu", "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", `--user-data-dir=${profile}`, "--window-size=1000,700", "--host-resolver-rules=MAP *.test 127.0.0.1", "about:blank"], { stdio: ["ignore", "ignore", "pipe", "pipe", "pipe"] });
let noise = "", n = 0, buf = "", bad = 0;
const wait = new Map(), sleep = ms => new Promise(r => setTimeout(r, ms));
p.stderr.on("data", d => noise += d);
p.stdio[4].on("data", d => { buf += d; for (let i; (i = buf.indexOf("\0")) >= 0; buf = buf.slice(i + 1)) { const m = JSON.parse(buf.slice(0, i)), w = wait.get(m.id); if (w) m.error ? w[1](new Error(m.error.message)) : w[0](m.result); } });
const send = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++n, [ok, no]); p.stdio[3].write(JSON.stringify({ id: n, method, params, sessionId }) + "\0"); });
const end = code => { if (windows) try { execFileSync("reg", ["delete", key, "/f"], { stdio: "ignore" }); } catch { /* it is gone */ } p.kill(); process.exit(code); };
const check = (ok, what) => { if (!ok) bad++; console.log(`${ok ? "  ok   " : "  WRONG"} ${name}: ${what}`); };
setTimeout(() => { console.log(`  WRONG ${name}: it took too long ${noise.slice(-400)}`); end(1); }, 150000);

// how the installer tells the browser who answers, but for the id that this copy of the extension has
function answers(exe, id) {
  const file = windows ? join(dir, "host.json") : join(profile, "NativeMessagingHosts", `${HOST}.json`);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, JSON.stringify({ name: HOST, description: "Winy", path: resolve(exe), type: "stdio", allowed_origins: [`chrome-extension://${id}/`] }));
  if (windows) execFileSync("reg", ["add", key, "/ve", "/t", "REG_SZ", "/d", file, "/f"], { stdio: "ignore" });
}

async function open(url) {
  const { targetId } = await send("Target.createTarget", { url: "about:blank" }), { sessionId: s } = await send("Target.attachToTarget", { targetId, flatten: true });
  await send("Page.enable", {}, s);
  // a dialog of the system cannot be answered here, so the files come from the test
  await send("Page.addScriptToEvaluateOnNewDocument", { source: "window.showOpenFilePicker = async () => window.picked.map(f => ({ getFile: async () => f }))" }, s);
  await send("Page.navigate", { url }, s);
  for (let i = 0; i < 40 && !(await js(s, "document.readyState === 'complete' && !!document.getElementById('f')")); i++) await sleep(250);
  await sleep(500);
  log.length = 0;
  return s;
}
const js = async (s, expression, more = {}) => (await send("Runtime.evaluate", { expression, ...more }, s)).result.value;
const said = async ms => { const until = Date.now() + ms; while (Date.now() < until && !log.some(l => /GOT|nothing/.test(l))) await sleep(50); await sleep(150); return log.splice(0).join(" | "); };
const choose = async (s, ...files) => { const { result } = await send("Runtime.evaluate", { expression: "f" }, s); await send("DOM.setFileInputFiles", { files, objectId: result.objectId }, s); };
const drop = async (s, file, y = 200) => { for (const type of ["dragEnter", "dragOver", "drop"]) await send("Input.dispatchDragEvent", { type, x: 60, y, data: { items: [], files: [file], dragOperationsMask: 1 } }, s); };
const goes = async (what, file) => { const r = await said(15000); check(r.includes(`GOT ${file}:`), `${what}: ${r}`); };
const stays = async (what, no = "") => { const r = await said(4000); check(r === no, `${what}: "${r}"`); };

try {
  const { id } = await send("Extensions.loadUnpacked", { path: extension });
  answers(office, id);
  const s = await open(`http://unggah.test:${port}/`), t = Date.now();
  await choose(s, at("foto.txt")); await goes("an own file goes", "foto.txt"); console.log(`        ${Date.now() - t} ms`);
  await choose(s, document_); await stays("an office document does not");
  await choose(s, at("salinan.pdf")); await stays("nor its copy under another name");
  await choose(s, at("beda.pdf")); await goes("a file of the same size goes", "beda.pdf");
  await choose(s, at("foto.txt"), document_); await stays("both together do not");
  await drop(s, at("foto.txt")); await goes("an own file is dropped", "foto.txt");
  await drop(s, document_); await stays("an office document is not");
  await drop(s, at("foto.txt"), 18); await goes("an own file is dropped on the button", "foto.txt");
  await drop(s, document_, 18); await stays("an office document is not");
  await drop(s, at("map")); await stays("a folder is looked at first");
  await js(s, "window.picked = [new File(['foto'], 'foto.txt')]; pick()"); await goes("the page's own dialog: an own file", "foto.txt");
  await js(s, `window.picked = [new File([Uint8Array.from(atob('${content.toString("base64")}'), c => c.charCodeAt())], 'x.pdf')]; pick()`); await stays("an office document", "nothing AbortError");
  const paste = (bytes, file) => js(s, `(async () => { const d = new DataTransfer(); d.items.add(new File([${bytes}], '${file}')); z.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, clipboardData: d })); })()`);
  await paste("'foto'", "foto.txt"); await goes("a paste by the page itself is left alone", "foto.txt");
  const k = await open(`http://berkas.kantor.test:${port}/`);
  await choose(k, document_); await goes("the site of the office gets it", basename(document_));
  answers(join(dir, windows ? "gone.exe" : "gone"), id);
  const g = await open(`http://unggah.test:${port}/`);
  await choose(g, document_); await goes("Winy was removed: nothing is held back", basename(document_));
  answers(windows ? join(process.env.SystemRoot, "System32", "where.exe") : "/bin/false", id); // it ends without an answer
  const d = await open(`http://unggah.test:${port}/`);
  await choose(d, at("foto.txt")); await stays("Winy does not answer: the person is asked");
  // the button of the note: it takes only a real click
  const box = await js(d, "JSON.stringify(document.documentElement.lastElementChild.getBoundingClientRect())"), { left, bottom } = JSON.parse(box);
  for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: left + 50, y: bottom - 30, button: "left", clickCount: 1 }, d);
  await goes("and may go on", "foto.txt");
} catch (e) { check(false, `${e.message} ${noise.slice(-400)}`); }
end(bad ? 1 : 0);
