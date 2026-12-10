// Plain for VS Code. Talks to `plain lsp` with no extra libraries.
const vscode = require("vscode");
const cp = require("child_process");

let proc = null;
let nextId = 1;
const pending = new Map();
let buffer = Buffer.alloc(0);
let diagnostics = null;

function plainPath() {
  return vscode.workspace.getConfiguration("plain").get("path") || "plain";
}

function send(msg) {
  if (!proc) return;
  const body = Buffer.from(JSON.stringify(msg), "utf8");
  proc.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
  proc.stdin.write(body);
}

function request(method, params) {
  const id = nextId++;
  return new Promise((resolve) => {
    pending.set(id, resolve);
    send({ jsonrpc: "2.0", id, method, params });
    setTimeout(() => {
      if (pending.has(id)) {
        pending.delete(id);
        resolve(null);
      }
    }, 3000);
  });
}

function notify(method, params) {
  send({ jsonrpc: "2.0", method, params });
}

function onData(chunk) {
  buffer = Buffer.concat([buffer, chunk]);
  for (;;) {
    const headerEnd = buffer.indexOf("\r\n\r\n");
    if (headerEnd < 0) return;
    const header = buffer.slice(0, headerEnd).toString();
    const m = /Content-Length:\s*(\d+)/i.exec(header);
    if (!m) {
      buffer = buffer.slice(headerEnd + 4);
      continue;
    }
    const len = parseInt(m[1], 10);
    if (buffer.length < headerEnd + 4 + len) return;
    const body = buffer.slice(headerEnd + 4, headerEnd + 4 + len).toString("utf8");
    buffer = buffer.slice(headerEnd + 4 + len);
    let msg;
    try {
      msg = JSON.parse(body);
    } catch (e) {
      continue;
    }
    if (msg.id !== undefined && pending.has(msg.id)) {
      pending.get(msg.id)(msg.result);
      pending.delete(msg.id);
    } else if (msg.method === "textDocument/publishDiagnostics") {
      const uri = vscode.Uri.parse(msg.params.uri);
      const list = msg.params.diagnostics.map((d) => {
        const r = new vscode.Range(d.range.start.line, d.range.start.character, d.range.end.line, d.range.end.character);
        const diag = new vscode.Diagnostic(r, d.message, vscode.DiagnosticSeverity.Error);
        diag.source = "plain";
        return diag;
      });
      diagnostics.set(uri, list);
    }
  }
}

function start(context) {
  try {
    proc = cp.spawn(plainPath(), ["lsp"], { stdio: ["pipe", "pipe", "ignore"] });
  } catch (e) {
    proc = null;
  }
  if (!proc) return;
  proc.on("error", () => {
    proc = null;
    vscode.window.showWarningMessage("Plain: I couldn't start the 'plain' program. Install Plain or set 'Plain: Path' in settings.");
  });
  proc.stdout.on("data", onData);
  request("initialize", { processId: process.pid, capabilities: {}, rootUri: null }).then(() => {
    notify("initialized", {});
    vscode.workspace.textDocuments.forEach(opened);
  });
}

function opened(doc) {
  if (doc.languageId !== "plain") return;
  notify("textDocument/didOpen", {
    textDocument: { uri: doc.uri.toString(), languageId: "plain", version: doc.version, text: doc.getText() },
  });
}

function activate(context) {
  diagnostics = vscode.languages.createDiagnosticCollection("plain");
  context.subscriptions.push(diagnostics);
  start(context);

  context.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument(opened),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (e.document.languageId !== "plain") return;
      notify("textDocument/didChange", {
        textDocument: { uri: e.document.uri.toString(), version: e.document.version },
        contentChanges: [{ text: e.document.getText() }],
      });
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      if (doc.languageId !== "plain") return;
      notify("textDocument/didClose", { textDocument: { uri: doc.uri.toString() } });
      diagnostics.delete(doc.uri);
    }),
    vscode.languages.registerCompletionItemProvider("plain", {
      async provideCompletionItems(doc, pos) {
        const res = await request("textDocument/completion", {
          textDocument: { uri: doc.uri.toString() },
          position: { line: pos.line, character: pos.character },
        });
        if (!res) return [];
        return res.map((i) => {
          const item = new vscode.CompletionItem(i.label, i.kind - 1);
          item.detail = i.detail;
          return item;
        });
      },
    }),
    vscode.languages.registerHoverProvider("plain", {
      async provideHover(doc, pos) {
        const res = await request("textDocument/hover", {
          textDocument: { uri: doc.uri.toString() },
          position: { line: pos.line, character: pos.character },
        });
        if (!res || !res.contents) return null;
        return new vscode.Hover(new vscode.MarkdownString(res.contents.value));
      },
    }),
    vscode.commands.registerCommand("plain.run", async () => {
      const ed = vscode.window.activeTextEditor;
      if (!ed) return;
      await ed.document.save();
      const term = vscode.window.terminals.find((t) => t.name === "Plain") || vscode.window.createTerminal("Plain");
      term.show();
      term.sendText(`"${plainPath()}" run "${ed.document.fileName}"`);
    })
  );
}

function deactivate() {
  if (proc) {
    notify("exit", {});
    proc.kill();
  }
}

module.exports = { activate, deactivate };
