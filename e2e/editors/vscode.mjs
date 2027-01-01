// What the extension asks of the module `vscode`, without the editor: the documents of a folder, the providers that it
// registers and what it shows. A value that the extension only makes keeps the arguments of its constructor.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

class Uri {
  constructor(fsPath) {
    this.scheme = "file";
    this.fsPath = fsPath;
    this.path = fsPath;
  }

  static file = (fsPath) => new Uri(fsPath);
  static parse = (text) => new Uri(fileURLToPath(text));
  static joinPath = (uri, ...parts) => new Uri(path.join(uri.fsPath, ...parts));
  toString = () => pathToFileURL(this.fsPath).href;
}

class Position {
  constructor(line, character) {
    Object.assign(this, { line, character });
  }
}

class Range {
  constructor(start, end) {
    Object.assign(this, { start, end });
  }

  /** As the editor writes it: no range of the protocol. */
  toJSON() {
    return [this.start, this.end];
  }
}

class Location {
  constructor(uri, range) {
    Object.assign(this, { uri, range });
  }
}

class TextEdit {
  constructor(range, newText) {
    Object.assign(this, { range, newText });
  }
}

class Diagnostic {
  constructor(range, message, severity) {
    Object.assign(this, { range, message, severity });
  }
}

class WorkspaceEdit {
  files = new Map();

  set(uri, edits) {
    this.files.set(uri.fsPath, edits);
  }
}

class MarkdownString {
  constructor(value) {
    this.value = value;
  }
}

class CompletionItem {
  constructor(label, kind) {
    Object.assign(this, { label, kind });
  }
}

class Kept {
  constructor(...given) {
    this.given = given;
  }
}

class Kind {
  constructor(value) {
    this.value = value;
  }

  append = (kind) => new Kind(this.value === "" ? kind : `${this.value}.${kind}`);
}

/** An event of the editor: the extension listens, and the session calls `fire`. */
function event() {
  const listeners = [];
  const listen = (listener) => {
    listeners.push(listener);
    return { dispose() {} };
  };
  return { listen, fire: (value) => listeners.forEach((listener) => listener(value)) };
}

/** A document of the folder that is open. */
class Document {
  constructor(uri) {
    this.uri = uri;
    this.version = 1;
    this.languageId = "typescript";
    this.text = fs.readFileSync(uri.fsPath, "utf8");
  }

  getText = () => this.text;

  offset({ line, character }) {
    const before = this.text.split("\n").slice(0, line);
    return before.reduce((sum, one) => sum + one.length + 1, character);
  }

  /** The place that is `more` characters after the first `needle`. */
  at(needle, more = 0) {
    const lines = this.text.slice(0, this.text.indexOf(needle) + more).split("\n");
    return new Position(lines.length - 1, lines.at(-1).length);
  }
}

export function editor(folder, program) {
  const [opened, changed, saved, closed, configured] = [event(), event(), event(), event(), event()];
  const [providers, commands, documents, diagnostics, log] = [{}, new Map(), [], new Map(), []];
  const dispose = { dispose() {} };
  const watchers = [];
  const languages = new Proxy({
    match: (selector, document) => selector.some(({ pattern }) => pattern.has(document.uri)) ? 10 : 0,
    createDiagnosticCollection: () => ({
      set: (uri, all) => diagnostics.set(uri.fsPath, all),
      clear: () => diagnostics.clear(),
      dispose() {},
    }),
  }, {
    get: (own, name) => own[name] ?? ((...given) => {
      providers[name] = given.find((one) => Object.keys(one).some((key) => key.startsWith("provide")));
      return dispose;
    }),
  });

  class RelativePattern {
    constructor(base, pattern) {
      Object.assign(this, { base, pattern });
    }

    has(uri) {
      const ending = this.pattern === "rt.toml" ? /\/rt\.toml$/ : /\.tsx?$/;
      return uri.fsPath.startsWith(this.base.fsPath + path.sep) && ending.test(uri.fsPath);
    }
  }

  const tasks = [];
  const known = {
    version: "1.90.0",
    Uri,
    Position,
    Range,
    Location,
    TextEdit,
    Diagnostic,
    WorkspaceEdit,
    MarkdownString,
    CompletionItem,
    RelativePattern,
    CodeActionKind: { Empty: new Kind("") },
    FoldingRangeKind: { Comment: 1, Imports: 2 },
    TaskGroup: { Build: "build", Test: "test" },
    TaskScope: { Workspace: 2 },
    languages,
    workspace: {
      textDocuments: documents,
      findFiles: async () => [Uri.file(path.join(folder, "rt.toml"))],
      getConfiguration: () => ({ get: () => program }),
      getWorkspaceFolder: (uri) => ({ uri }),
      asRelativePath: (uri) => uri.fsPath,
      createFileSystemWatcher: ({ base, pattern }) => {
        const [created, rewritten, deleted] = [event(), event(), event()];
        watchers.push({ base, pattern, created });
        return { onDidCreate: created.listen, onDidChange: rewritten.listen, onDidDelete: deleted.listen, dispose() {} };
      },
      onDidOpenTextDocument: opened.listen,
      onDidChangeTextDocument: changed.listen,
      onDidSaveTextDocument: saved.listen,
      onDidCloseTextDocument: closed.listen,
      onDidChangeConfiguration: configured.listen,
    },
    window: {
      createOutputChannel: () => ({ append: (text) => log.push(text), appendLine: (text) => log.push(`${text}\n`), show() {}, dispose() {} }),
      showErrorMessage: async (text) => void log.push(`${text}\n`),
      showWarningMessage: async (text) => void log.push(`${text}\n`),
    },
    commands: { registerCommand: (name, run) => (commands.set(name, run), dispose) },
    tasks: { registerTaskProvider: (_, provider) => (tasks.push(provider), dispose), executeTask: async (one) => void tasks.push(one) },
  };
  const module = new Proxy(known, { get: (own, name) => own[name] ?? Kept });

  return {
    module,
    providers,
    commands,
    diagnostics,
    log,
    tasks,
    open(name) {
      const document = new Document(Uri.file(path.join(folder, name)));
      documents.push(document);
      opened.fire(document);
      return document;
    },
    /** Applies edits to a document, the last one first, as the editor does. */
    edit(document, edits) {
      const contentChanges = edits.map(({ range, newText }) => ({ range: new Range(range.start, range.end), text: newText }));
      contentChanges.sort((a, b) => document.offset(b.range.start) - document.offset(a.range.start));
      for (const { range, text } of contentChanges) {
        const [start, end] = [document.offset(range.start), document.offset(range.end)];
        document.text = document.text.slice(0, start) + text + document.text.slice(end);
      }
      document.version += 1;
      changed.fire({ document, contentChanges });
    },
    /** Writes a file that no document has, as another program does; the watchers of its folder see it. */
    write(name, text) {
      const uri = Uri.file(path.join(folder, name));
      fs.writeFileSync(uri.fsPath, text);
      const sees = ({ base, pattern }) => uri.fsPath.startsWith(base.fsPath) && path.matchesGlob(name, pattern);
      watchers.filter(sees).forEach(({ created }) => created.fire(uri));
    },
    save(document) {
      fs.writeFileSync(document.uri.fsPath, document.text);
      saved.fire(document);
    },
  };
}
