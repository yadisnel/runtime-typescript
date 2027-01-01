// The extension of VS Code: it starts `rt lsp` for the folders with an `rt.toml`, gives it the open
// documents and shows what it answers.
"use strict";

const path = require("node:path");
const vscode = require("vscode");
const { Client } = require("./client.js");
const convert = require("./convert.js");

const MANIFEST = "rt.toml";
const COMMANDS = ["dev", "test", "build"];
/** The server starts again by itself this many times in this many milliseconds. */
const RESTARTS = 4;
const RESTART_WINDOW = 180_000;
/** The server hears at once of all the files that change within this many milliseconds. */
const TOGETHER = 50;
/** What the protocol calls each change of a file. */
const CHANGES = { created: 1, changed: 2, deleted: 3 };

/** The language server and what depends on its answers. */
class Server {
  constructor(folders, output) {
    this.folders = folders;
    this.output = output;
    this.selector = [
      ...folders.map((folder) => ({ scheme: "file", pattern: new vscode.RelativePattern(folder, "**/*.{ts,tsx}") })),
      ...folders.map((folder) => ({ scheme: "file", pattern: new vscode.RelativePattern(folder, MANIFEST) })),
    ];
    this.diagnostics = vscode.languages.createDiagnosticCollection("rt");
    this.providers = [];
    this.watchers = [];
    this.files = new Map();
    this.starts = [];
  }

  has(document) {
    return vscode.languages.match(this.selector, document) > 0;
  }

  async start() {
    this.starts = [...this.starts.filter((at) => Date.now() - at < RESTART_WINDOW), Date.now()];
    const program = vscode.workspace.getConfiguration("rt").get("path", "rt");
    const client = new Client(program, {
      onNotification: (method, params) => this.notified(method, params),
      onRequest: (method, params) => this.asked(method, params),
      onLog: (text) => this.output.append(text),
      onExit: (why) => this.exited(client, why),
    });
    this.client = client;
    const answer = await client.request("initialize", {
      processId: process.pid,
      clientInfo: { name: "vscode", version: vscode.version },
      rootUri: this.folders[0].toString(),
      workspaceFolders: this.folders.map((uri) => ({ uri: uri.toString(), name: path.basename(uri.fsPath) })),
      capabilities: {
        general: { positionEncodings: ["utf-16"] },
        workspace: {
          workspaceEdit: { documentChanges: true, resourceOperations: ["rename"] },
          didChangeWatchedFiles: { dynamicRegistration: true },
        },
      },
    });
    client.notify("initialized", {});
    this.ready = client;
    this.provide(answer.capabilities);
    vscode.workspace.textDocuments.forEach((document) => this.opened(document));
  }

  exited(client, why) {
    if (this.client !== client) {
      return;
    }
    this.ready = undefined;
    this.unwatch();
    this.diagnostics.clear();
    this.output.appendLine(`The language server stopped: ${why}.`);
    if (this.starts.length < RESTARTS) {
      this.run();
      return;
    }
    vscode.window.showErrorMessage(`rt: the language server stopped: ${why}.`, "Show the log").then((chosen) => {
      if (chosen !== undefined) {
        this.output.show();
      }
    });
  }

  /** Starts the server. When it cannot start, `exited` has said it. */
  run() {
    this.start().catch((error) => this.output.appendLine(error.message));
  }

  async stop() {
    const client = this.client;
    this.client = undefined;
    this.ready = undefined;
    this.unwatch();
    this.diagnostics.clear();
    await client?.stop();
  }

  notified(method, params) {
    if (method === "textDocument/publishDiagnostics") {
      this.diagnostics.set(convert.uri(params.uri), params.diagnostics.map(convert.diagnostic));
    } else if (method === "window/logMessage") {
      this.output.appendLine(params.message);
    } else if (method === "window/showMessage") {
      vscode.window.showWarningMessage(params.message);
    }
  }

  /** Does what the server asks for; `undefined` for a method that this editor has not. */
  asked(method, { registrations = [] }) {
    if (method !== "client/registerCapability") {
      return undefined;
    }
    const wanted = registrations.filter((one) => one.method === "workspace/didChangeWatchedFiles");
    wanted.flatMap((one) => one.registerOptions.watchers).forEach(({ globPattern }) => this.watch(globPattern));
    return null;
  }

  /** Tells the server of the files of a pattern that change in the disk. */
  watch(pattern) {
    for (const folder of this.folders) {
      const watcher = vscode.workspace.createFileSystemWatcher(new vscode.RelativePattern(folder, pattern));
      watcher.onDidCreate((uri) => this.touched(uri, CHANGES.created));
      watcher.onDidChange((uri) => this.touched(uri, CHANGES.changed));
      watcher.onDidDelete((uri) => this.touched(uri, CHANGES.deleted));
      this.watchers.push(watcher);
    }
  }

  touched(uri, type) {
    if (this.files.size === 0) {
      this.telling = setTimeout(() => {
        const changes = [...this.files].map(([name, kind]) => ({ uri: name, type: kind }));
        this.files.clear();
        this.ready?.notify("workspace/didChangeWatchedFiles", { changes });
      }, TOGETHER);
    }
    this.files.set(uri.toString(), type);
  }

  unwatch() {
    clearTimeout(this.telling);
    this.files.clear();
    this.watchers.forEach((watcher) => watcher.dispose());
    this.watchers = [];
  }

  opened(document) {
    if (this.has(document)) {
      const { languageId, version } = document;
      const textDocument = { uri: document.uri.toString(), languageId, version, text: document.getText() };
      this.ready?.notify("textDocument/didOpen", { textDocument });
    }
  }

  changed({ document, contentChanges }) {
    if (contentChanges.length > 0 && this.has(document)) {
      this.ready?.notify("textDocument/didChange", {
        textDocument: { uri: document.uri.toString(), version: document.version },
        contentChanges: contentChanges.map(({ range, text }) => ({ range: convert.sentRange(range), text })),
      });
    }
  }

  told(method, document) {
    if (this.has(document)) {
      this.ready?.notify(method, { textDocument: { uri: document.uri.toString() } });
    }
  }

  /** Asks about a document and turns the answer into a value of the editor; none while the server does not run. */
  async ask(method, document, more, cancellation, turn) {
    if (this.ready === undefined) {
      return undefined;
    }
    const params = { textDocument: { uri: document.uri.toString() }, ...more };
    const answer = await this.ready.request(method, params, cancellation);
    return answer === null || cancellation?.isCancellationRequested ? undefined : turn(answer);
  }

  /** Registers what the server says it has, once. */
  provide(capabilities) {
    if (this.providers.length > 0) {
      return;
    }
    const { languages } = vscode;
    const of = this.selector;
    const at = (method, turn) => (document, position, token) =>
      this.ask(`textDocument/${method}`, document, { position }, token, turn);
    const whole = (method, turn) => (document, token) =>
      this.ask(`textDocument/${method}`, document, {}, token, turn);
    const places = (answer) => convert.list(Array.isArray(answer) ? answer : [answer], convert.location);
    const add = (provider) => this.providers.push(provider);

    add(languages.registerHoverProvider(of, {
      provideHover: at("hover", (hover) =>
        new vscode.Hover(convert.markdown(hover.contents), hover.range && convert.range(hover.range))),
    }));
    add(languages.registerDefinitionProvider(of, { provideDefinition: at("definition", places) }));
    add(languages.registerTypeDefinitionProvider(of, { provideTypeDefinition: at("typeDefinition", places) }));
    add(languages.registerImplementationProvider(of, { provideImplementation: at("implementation", places) }));
    add(languages.registerReferenceProvider(of, {
      provideReferences: (document, position, context, token) =>
        this.ask("textDocument/references", document, { position, context }, token, places),
    }));
    add(languages.registerCompletionItemProvider(of, {
      provideCompletionItems: at("completion", (answer) => convert.list(answer.items ?? answer, convert.completion)),
    }, ...(capabilities.completionProvider?.triggerCharacters ?? [])));
    add(languages.registerSignatureHelpProvider(of, {
      provideSignatureHelp: at("signatureHelp", convert.signatureHelp),
    }, ...(capabilities.signatureHelpProvider?.triggerCharacters ?? [])));
    add(languages.registerRenameProvider(of, {
      prepareRename: at("prepareRename", ({ range, placeholder }) => ({ range: convert.range(range), placeholder })),
      provideRenameEdits: (document, position, newName, token) =>
        this.ask("textDocument/rename", document, { position, newName }, token, convert.workspaceEdit),
    }));
    add(languages.registerCodeActionsProvider(of, {
      provideCodeActions: (document, range, context, token) => {
        const only = context.only && [context.only.value];
        const known = context.diagnostics.filter((one) => one.source === "rt").map(convert.sentDiagnostic);
        const asked = { range: convert.sentRange(range), context: { diagnostics: known, only } };
        return this.ask("textDocument/codeAction", document, asked, token, (all) => convert.list(all, convert.action));
      },
    }));
    add(languages.registerDocumentFormattingEditProvider(of, {
      provideDocumentFormattingEdits: (document, options, token) =>
        this.ask("textDocument/formatting", document, { options }, token, (all) => convert.list(all, convert.edit)),
    }));
    add(languages.registerDocumentSymbolProvider(of, {
      provideDocumentSymbols: whole("documentSymbol", (all) => convert.list(all, convert.documentSymbol)),
    }));
    add(languages.registerWorkspaceSymbolProvider({
      provideWorkspaceSymbols: async (query, token) => {
        const all = await this.ready?.request("workspace/symbol", { query }, token);
        return convert.list(all, convert.workspaceSymbol);
      },
    }));
    add(languages.registerInlayHintsProvider(of, {
      provideInlayHints: (document, range, token) =>
        this.ask("textDocument/inlayHint", document, { range: convert.sentRange(range) }, token, (all) =>
          convert.list(all, convert.inlayHint)),
    }));
    add(languages.registerFoldingRangeProvider(of, {
      provideFoldingRanges: (document, _context, token) =>
        this.ask("textDocument/foldingRange", document, {}, token, (all) => convert.list(all, convert.folding)),
    }));
    add(languages.registerSelectionRangeProvider(of, {
      provideSelectionRanges: (document, positions, token) =>
        this.ask("textDocument/selectionRange", document, { positions }, token, (all) =>
          convert.list(all, convert.selection)),
    }));
    add(languages.registerCodeLensProvider(of, {
      provideCodeLenses: whole("codeLens", (all) => convert.list(all, convert.lens)),
    }));
    const tokens = capabilities.semanticTokensProvider?.legend;
    if (tokens !== undefined) {
      add(languages.registerDocumentSemanticTokensProvider(of, {
        provideDocumentSemanticTokens: whole("semanticTokens/full", ({ data }) =>
          new vscode.SemanticTokens(new Uint32Array(data))),
      }, new vscode.SemanticTokensLegend(tokens.tokenTypes, tokens.tokenModifiers)));
    }
  }

  dispose() {
    this.providers.forEach((provider) => provider.dispose());
    this.unwatch();
    this.diagnostics.dispose();
  }
}

/** A task that runs a command of rt in the folder of a project. */
function task(folder, definition) {
  const program = vscode.workspace.getConfiguration("rt").get("path", "rt");
  const args = [definition.command, ...(definition.args ?? [])];
  const execution = new vscode.ProcessExecution(program, args, { cwd: folder.fsPath });
  const scope = vscode.workspace.getWorkspaceFolder(folder) ?? vscode.TaskScope.Workspace;
  const name = `${definition.command} (${path.basename(folder.fsPath)})`;
  const out = new vscode.Task(definition, scope, name, "rt", execution);
  out.group = { build: vscode.TaskGroup.Build, test: vscode.TaskGroup.Test }[definition.command];
  return out;
}

/** The project of the open document, or the only one, or the one the person picks. */
async function project(folders) {
  const open = vscode.window.activeTextEditor?.document.uri.fsPath;
  const around = folders.filter((folder) => open?.startsWith(folder.fsPath + path.sep));
  if (around.length > 0) {
    return around.reduce((a, b) => (b.fsPath.length > a.fsPath.length ? b : a));
  }
  if (folders.length === 1) {
    return folders[0];
  }
  const items = folders.map((folder) => ({ label: vscode.workspace.asRelativePath(folder), folder }));
  return (await vscode.window.showQuickPick(items, { placeHolder: "Project" }))?.folder;
}

async function runTask(folders, definition) {
  const folder = await project(folders);
  if (folder !== undefined) {
    await vscode.tasks.executeTask(task(folder, { type: "rt", ...definition }));
  }
}

let server;

async function activate(context) {
  const manifests = await vscode.workspace.findFiles(`**/${MANIFEST}`, "**/{node_modules,target}/**");
  const folders = manifests.map((uri) => vscode.Uri.joinPath(uri, "..")).sort((a, b) => (a.path < b.path ? -1 : 1));
  if (folders.length === 0) {
    return;
  }
  const output = vscode.window.createOutputChannel("rt");
  server = new Server(folders, output);
  const { commands, tasks, workspace } = vscode;
  const restart = async () => {
    await server.stop();
    server.starts = [];
    server.run();
  };
  context.subscriptions.push(
    output,
    server,
    workspace.onDidOpenTextDocument((document) => server.opened(document)),
    workspace.onDidChangeTextDocument((change) => server.changed(change)),
    workspace.onDidSaveTextDocument((document) => server.told("textDocument/didSave", document)),
    workspace.onDidCloseTextDocument((document) => server.told("textDocument/didClose", document)),
    workspace.onDidChangeConfiguration((change) => change.affectsConfiguration("rt.path") && restart()),
    commands.registerCommand("rt.restart", restart),
    // What the lenses of the server run: the command of rt and its arguments.
    commands.registerCommand("rt.run", (command, ...args) => runTask(folders, { command, args })),
    ...COMMANDS.map((command) => commands.registerCommand(`rt.${command}`, () => runTask(folders, { command }))),
    tasks.registerTaskProvider("rt", {
      provideTasks: () => folders.flatMap((folder) => COMMANDS.map((command) => task(folder, { type: "rt", command }))),
      resolveTask: (given) => {
        const { scope } = given;
        const folder = scope?.uri === undefined ? folders[0] : scope.uri;
        return task(folder, given.definition);
      },
    }),
  );
  server.run();
}

const deactivate = () => server?.stop();

module.exports = { activate, deactivate };
