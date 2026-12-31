// The values of the protocol as those of the editor. The kinds of the protocol count from 1 and most of the editor's from 0.
"use strict";

const vscode = require("vscode");

const uri = (text) => vscode.Uri.parse(text);
const position = (at) => new vscode.Position(at.line, at.character);
const range = (of) => new vscode.Range(position(of.start), position(of.end));
/** A range for the server: the editor writes its own as a list of two positions. */
const sentRange = ({ start, end }) => ({ start, end });
const location = (of) => new vscode.Location(uri(of.uri), range(of.range));
const edit = (of) => new vscode.TextEdit(range(of.range), of.newText);
const list = (values, one) => (values ?? []).map(one);

function markdown(contents) {
  const text = typeof contents === "string" ? contents : contents.value;
  return new vscode.MarkdownString(text);
}

function workspaceEdit(of) {
  const out = new vscode.WorkspaceEdit();
  for (const change of of.documentChanges ?? []) {
    if (change.kind === "rename") {
      out.renameFile(uri(change.oldUri), uri(change.newUri));
    } else {
      out.set(uri(change.textDocument.uri), change.edits.map(edit));
    }
  }
  for (const [file, edits] of Object.entries(of.changes ?? {})) {
    out.set(uri(file), edits.map(edit));
  }
  return out;
}

const command = (of) => ({ title: of.title, command: of.command, arguments: of.arguments });

function diagnostic(of) {
  const out = new vscode.Diagnostic(range(of.range), of.message, of.severity - 1);
  out.source = of.source;
  out.code = of.code;
  out.relatedInformation = list(
    of.relatedInformation,
    (one) => new vscode.DiagnosticRelatedInformation(location(one.location), one.message),
  );
  return out;
}

/** The parts of a diagnostic that the server knows one by. */
const sentDiagnostic = (of) => ({ range: sentRange(of.range), message: of.message, code: of.code });

function completion(of) {
  const out = new vscode.CompletionItem(of.label, of.kind === undefined ? undefined : of.kind - 1);
  out.detail = of.detail;
  out.documentation = of.documentation === undefined ? undefined : markdown(of.documentation);
  out.sortText = of.sortText;
  out.filterText = of.filterText;
  if (of.textEdit !== undefined) {
    out.range = range(of.textEdit.range);
  }
  const text = of.textEdit?.newText ?? of.insertText ?? of.label;
  out.insertText = of.insertTextFormat === 2 ? new vscode.SnippetString(text) : text;
  out.additionalTextEdits = list(of.additionalTextEdits, edit);
  return out;
}

function action(of) {
  const out = new vscode.CodeAction(of.title, vscode.CodeActionKind.Empty.append(of.kind));
  out.edit = of.edit === undefined ? undefined : workspaceEdit(of.edit);
  out.isPreferred = of.isPreferred;
  out.diagnostics = list(of.diagnostics, diagnostic);
  return out;
}

function documentSymbol(of) {
  const { name, detail, kind } = of;
  const out = new vscode.DocumentSymbol(name, detail ?? "", kind - 1, range(of.range), range(of.selectionRange));
  out.children = list(of.children, documentSymbol);
  return out;
}

const workspaceSymbol = (of) =>
  new vscode.SymbolInformation(of.name, of.kind - 1, of.containerName ?? "", location(of.location));

function signatureHelp(of) {
  const out = new vscode.SignatureHelp();
  out.activeSignature = of.activeSignature ?? 0;
  out.activeParameter = of.activeParameter ?? 0;
  out.signatures = of.signatures.map((one) => {
    const documentation = one.documentation === undefined ? undefined : markdown(one.documentation);
    const signature = new vscode.SignatureInformation(one.label, documentation);
    signature.parameters = list(one.parameters, (parameter) => new vscode.ParameterInformation(parameter.label));
    return signature;
  });
  return out;
}

function inlayHint(of) {
  const out = new vscode.InlayHint(position(of.position), of.label, of.kind);
  out.paddingLeft = of.paddingLeft;
  out.paddingRight = of.paddingRight;
  return out;
}

const FOLDS = { comment: vscode.FoldingRangeKind.Comment, imports: vscode.FoldingRangeKind.Imports };
const folding = (of) => new vscode.FoldingRange(of.startLine, of.endLine, FOLDS[of.kind]);

const selection = (of) =>
  new vscode.SelectionRange(range(of.range), of.parent === undefined ? undefined : selection(of.parent));

const lens = (of) => new vscode.CodeLens(range(of.range), command(of.command));

module.exports = {
  action,
  completion,
  diagnostic,
  documentSymbol,
  edit,
  folding,
  inlayHint,
  lens,
  list,
  location,
  markdown,
  range,
  selection,
  sentDiagnostic,
  sentRange,
  signatureHelp,
  uri,
  workspaceEdit,
  workspaceSymbol,
};
