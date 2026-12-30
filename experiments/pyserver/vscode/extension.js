const vscode = require("vscode");
const path = require("path");
const NAME = /^[A-Za-z0-9_-][A-Za-z0-9_.-]*(\/[A-Za-z0-9_-][A-Za-z0-9_.-]*){0,4}$/;
const LIMIT = 15000;

function activate(context) {
  let checker;
  try { checker = require("./checker"); } catch (e) { /* missing */ }
  if (!checker || checker.VERSION !== 1) {
    vscode.window.showErrorMessage("違反チェッカーが無いため aruaru-llm は動きません / checker missing: aruaru-llm is disabled");
    return;
  }
  let panel, token = "", files = [];
  const store = () => context.globalState.get("projects", {});
  const post = m => panel && panel.webview.postMessage(m);
  const refresh = () => post({ type: "state", projects: Object.keys(store()), files: files.map(f => f.name) });

  async function call(route, body) {
    const base = new URL(vscode.workspace.getConfiguration("aruaru").get("server"));
    if (base.protocol !== "https:" && !["localhost", "127.0.0.1"].includes(base.hostname)) throw new Error("https only");
    const r = await fetch(new URL(route, base), { method: "POST", redirect: "error", body: JSON.stringify(body),
      headers: { "content-type": "application/json", authorization: "Bearer " + token } });
    const v = await r.json();
    if (!r.ok) throw Object.assign(new Error(v.detail), { status: r.status });
    return v;
  }
  async function login() {
    const email = await vscode.window.showInputBox({ prompt: "ID: email", ignoreFocusOut: true });
    if (!email) return false;
    await call("/aruaru.Auth/RequestCode", { email });
    const code = await vscode.window.showInputBox({ prompt: "ワンタイムパスワード / one-time password", ignoreFocusOut: true });
    if (!code) return false;
    token = (await call("/aruaru.Auth/VerifyCode", { email, code })).token;
    return true;
  }
  function add(name, text) {
    files = files.filter(f => f.name !== name).concat({ name, text });
    refresh();
  }
  async function attach(folders) {
    const picked = await vscode.window.showOpenDialog({ canSelectMany: true, canSelectFiles: !folders, canSelectFolders: folders });
    for (const uri of picked || []) await walk(uri, path.basename(uri.fsPath), folders);
  }
  async function walk(uri, name, folder) {
    if (files.length >= 20 || /(^|\/)(\.[^/]*|node_modules|target|dist|.*\.(pem|key|pfx))$/i.test(name)) return; // 鍵や隠しファイルは読まない
    const stat = await vscode.workspace.fs.stat(uri);
    if (stat.type & vscode.FileType.SymbolicLink) return;
    if (stat.type === vscode.FileType.Directory) {
      for (const [child] of await vscode.workspace.fs.readDirectory(uri)) await walk(vscode.Uri.joinPath(uri, child), name + "/" + child, folder);
    } else if (stat.size <= LIMIT) {
      const text = Buffer.from(await vscode.workspace.fs.readFile(uri)).toString("utf8");
      if (!text.includes("\0")) add(name, text);
    }
  }
  async function send(m) {
    const verdict = checker.check(m.task + "\n" + m.refs, files);
    if (verdict.blocked) throw new Error("違反のおそれがあるため送りません / blocked by the checker");
    if (verdict.warnings.length) {
      const ok = await vscode.window.showWarningMessage("ライセンス表記のあるファイルです。利用の権利はありますか / Licensed text found, do you have the right to use it? " + verdict.warnings.join(", "), { modal: true }, "OK");
      if (ok !== "OK") throw new Error("中止 / cancelled");
    }
    const body = { mode: m.mode, task: m.task, refs: m.refs, teach: m.teach, attachments: files, files: {} };
    let job;
    try { job = await call("/aruaru.Public/Ask", body); }
    catch (e) { if (e.status !== 401 || !(await login())) throw e; job = await call("/aruaru.Public/Ask", body); }
    for (let i = 0; i < 300; i++) {
      await new Promise(done => setTimeout(done, 3000));
      const v = await call("/aruaru.Public/Result", job);
      if (v.state === "done") return v;
      if (v.state === "failed") break;
    }
    throw new Error("作成できませんでした / failed");
  }
  async function write(changed) {
    const root = vscode.workspace.workspaceFolders?.[0]?.uri;
    const names = Object.keys(changed).filter(n => NAME.test(n));
    if (!root || !names.length) return;
    const ok = await vscode.window.showWarningMessage("次のファイルを書き込みますか(同名は上書き) / Write these files (overwrites)?\n" + names.join("\n"), { modal: true }, "OK");
    if (ok !== "OK") return;
    for (const n of names) await vscode.workspace.fs.writeFile(vscode.Uri.joinPath(root, ...n.split("/")), Buffer.from(changed[n], "utf8"));
  }
  async function handle(m) {
    try {
      if (m.type === "attach") await attach(m.folders);
      if (m.type === "clear") { files = []; refresh(); }
      if (m.type === "send") {
        const v = await send(m);
        post({ type: "reply", text: v.files ? v.changed.join(", ") + "\n" + v.note : v.reply });
        if (v.files) await write(Object.fromEntries(v.changed.map(n => [n, v.files[n]])));
      }
      if (m.type === "save") { await context.globalState.update("projects", { ...store(), [m.name]: m.log }); refresh(); }
      if (m.type === "load") post({ type: "log", name: m.name, log: store()[m.name] || [] });
      if (m.type === "delete") {
        const all = store(); delete all[m.name];
        await context.globalState.update("projects", all); refresh();
      }
    } catch (e) { post({ type: "error", text: e.message }); }
  }
  function open() {
    if (panel) return panel.reveal();
    panel = vscode.window.createWebviewPanel("aruaru", "aruaru-llm", vscode.ViewColumn.Beside, { enableScripts: true, retainContextWhenHidden: true });
    panel.onDidDispose(() => { panel = undefined; });
    panel.webview.onDidReceiveMessage(handle);
    panel.webview.html = html();
  }
  context.subscriptions.push(
    vscode.commands.registerCommand("aruaru.chat", open),
    vscode.commands.registerCommand("aruaru.askSelection", () => {
      const e = vscode.window.activeTextEditor;
      if (!e || e.selection.isEmpty) return;
      const s = e.selection;
      add(`${path.basename(e.document.fileName)}:${s.start.line + 1}-${s.end.line + 1}`, e.document.getText(s).slice(0, LIMIT));
      open();
    }));
}

function html() {
  const nonce = require("crypto").randomBytes(16).toString("base64");
  return `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'">
<style>body{font-family:var(--vscode-font-family)}textarea,input,select{width:100%;box-sizing:border-box;margin:3px 0;background:var(--vscode-input-background);color:var(--vscode-input-foreground)}
button{border:0;border-radius:6px;padding:6px 10px;margin:2px;color:#fff;background:#7c3aed}button.g{background:#059669}button.o{background:#ea580c}
.user{border-left:4px solid #2563eb;padding:4px 8px}.ai{border-left:4px solid #db2777;padding:4px 8px}.err{color:#dc2626}pre{white-space:pre-wrap}pre.code{background:#111827;color:#a7f3d0;padding:8px;border-radius:6px}label input{width:auto}</style>
<input id="name" placeholder="プロジェクト名・タイトル / project name"><button class="g" id="save">保存 / Save</button>
<select id="list"></select><button id="load">開く / Open</button><button class="o" id="del">削除 / Delete</button>
<div id="log"></div>
<div id="files"></div><button id="af">ファイル添付 / Files</button><button id="ad">フォルダー添付 / Folders</button><button class="o" id="clr">添付を外す / Clear</button>
<textarea id="refs" rows="2" placeholder="参考の開発案件・資料の URL や文章 / reference URLs or text"></textarea>
<textarea id="task" rows="4" placeholder="依頼・質問 / request or question"></textarea>
<label><input type="checkbox" id="teach"> 教室モード / teaching mode</label><br>
<button class="g" id="ask">相談 / Ask</button><button id="build">作る・直す / Build or fix</button>
<script nonce="${nonce}">
const api = acquireVsCodeApi(), $ = id => document.getElementById(id), log = [];
function show(who, text) {
  const d = document.createElement("div"); d.className = who;
  text.split("\\u0060\\u0060\\u0060").forEach((part, i) => { const p = document.createElement("pre"); if (i % 2) p.className = "code"; p.textContent = part; d.append(p); });
  $("log").append(d);
}
function send(mode) {
  const task = $("task").value.trim(); if (!task) return;
  log.push(["user", task]); show("user", task); $("task").value = "";
  api.postMessage({ type: "send", mode, task, refs: $("refs").value, teach: $("teach").checked });
}
$("ask").onclick = () => send("chat"); $("build").onclick = () => send("build");
$("af").onclick = () => api.postMessage({ type: "attach", folders: false });
$("ad").onclick = () => api.postMessage({ type: "attach", folders: true });
$("clr").onclick = () => api.postMessage({ type: "clear" });
$("save").onclick = () => { const name = $("name").value.trim(); if (name) api.postMessage({ type: "save", name, log }); };
$("load").onclick = () => api.postMessage({ type: "load", name: $("list").value });
$("del").onclick = () => api.postMessage({ type: "delete", name: $("list").value });
addEventListener("message", ({ data: m }) => {
  if (m.type === "reply") { log.push(["ai", m.text]); show("ai", m.text); }
  if (m.type === "error") show("err", m.text);
  if (m.type === "state") { $("files").textContent = m.files.join(", "); $("list").replaceChildren(...m.projects.map(n => new Option(n, n))); }
  if (m.type === "log") { log.length = 0; $("log").textContent = ""; $("name").value = m.name; for (const [w, t] of m.log) { log.push([w, t]); show(w, t); } }
});
api.postMessage({ type: "clear" });
</script>`;
}

exports.activate = activate;
