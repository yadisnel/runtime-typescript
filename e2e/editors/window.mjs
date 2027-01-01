// A person in a window of VS Code, which runs `run` with `--extensionTestsPath`. It writes what the editor shows in the
// file that `RT_SHOWN` names.
import fs from "node:fs";
import path from "node:path";

import * as vscode from "vscode";

const PATIENCE = 60_000;
const lines = [];
const show = (line) => lines.push(line);
const ask = (command, ...given) => vscode.commands.executeCommand(`vscode.execute${command}`, ...given);
/** The places without the repeated ones, in order. */
const places = (all) =>
  [...new Set(all.map(({ uri, range }) => `${path.basename(uri.fsPath)}:${range.start.line + 1}`))].sort().join(" ");

/** Asks until the answer is `right`: the server answers nothing while it starts. */
async function until(what, answer, right) {
  const start = Date.now();
  for (;;) {
    const given = await answer();
    if (right(given)) {
      return given;
    }
    if (Date.now() - start > PATIENCE) {
      throw new Error(`${what}\n${lines.join("\n")}`);
    }
    await new Promise((next) => setTimeout(next, 50));
  }
}

async function apply(edit) {
  if (!(await vscode.workspace.applyEdit(edit)) || !(await vscode.workspace.saveAll())) {
    throw new Error("the editor does not take the change");
  }
}

function at(document, text, more = 0) {
  return document.positionAt(document.getText().indexOf(text) + more);
}

async function edits(folder) {
  const open = (name) => vscode.workspace.openTextDocument(vscode.Uri.joinPath(folder, name));
  const [use, shapes] = [await open("src/main.ts"), await open("src/shapes.ts")];
  await vscode.window.showTextDocument(use);
  const problems = async () => vscode.languages.getDiagnostics(use.uri).filter(({ source }) => source === "rt");
  const wrong = await until("no diagnostic comes", problems, (all) => all.length > 0);
  for (const { code, source, range } of wrong) {
    show(`problem ${source} ${code?.value ?? code} ${range.start.line + 1}`);
  }

  const actions = await ask("CodeActionProvider", use.uri, wrong[0].range);
  await apply(actions.find(({ edit, isPreferred }) => edit !== undefined && isPreferred).edit);
  await until("the problem stays", problems, (all) => all.length === 0);
  show(`fixed: ${use.getText().split("\n").at(-2)}`);

  const call = at(use, "area(");
  const hovers = await ask("HoverProvider", use.uri, call);
  const texts = hovers.flatMap(({ contents }) => contents.map((content) => content.value ?? content));
  show(`hover: ${texts.some((text) => text.includes("function area("))}`);
  show(`definition: ${places(await ask("DefinitionProvider", use.uri, call))}`);
  show(`references: ${places(await ask("ReferenceProvider", use.uri, call))}`);
  const { items } = await ask("CompletionItemProvider", use.uri, at(use, "square.size", "square.".length));
  const labels = new Set(items.map(({ label }) => label.label ?? label));
  show(`completion: ${labels.has("size") ? "size" : [...labels]}`);

  const late = new vscode.WorkspaceEdit();
  late.insert(use.uri, new vscode.Position(0, 0), 'import "./late.ts";\n');
  await apply(late);
  await until("the file is missed", problems, (all) => all.length > 0);
  fs.writeFileSync(path.join(folder.fsPath, "src/late.ts"), "export const late = 1;\n");
  await until("the new file is not seen", problems, (all) => all.length === 0);
  const back = new vscode.WorkspaceEdit();
  back.delete(use.uri, new vscode.Range(0, 0, 1, 0));
  await apply(back);
  show("another program wrote the file: no problem");

  const { placeholder } = await vscode.commands.executeCommand("vscode.prepareRename", use.uri, call);
  show(`name to change: ${placeholder}`);
  await apply(await ask("DocumentRenameProvider", use.uri, call, "surface"));
  show(`renamed: ${[use, shapes].map((document) => document.getText().split("surface").length - 1)}`);
  const indent = new vscode.WorkspaceEdit();
  indent.insert(shapes.uri, at(shapes, "return"), "    ");
  await apply(indent);
  const format = new vscode.WorkspaceEdit();
  format.set(shapes.uri, await ask("FormatDocumentProvider", shapes.uri, { tabSize: 2, insertSpaces: true }));
  await apply(format);
  show(`formatted: ${shapes.getText().includes("\n  return")}`);

  await vscode.commands.executeCommand("rt.restart");
  const found = () => ask("DefinitionProvider", use.uri, call);
  show(`after a restart: ${places(await until("no answer after it starts again", found, (all) => all.length > 0))}`);
  const started = new Promise((resolve) => vscode.tasks.onDidStartTask(({ execution }) => resolve(execution)));
  await vscode.commands.executeCommand("rt.test");
  const execution = await started;
  show(`task: ${execution.task.name}`);
  execution.terminate();
}

export async function run() {
  await edits(vscode.workspace.workspaceFolders[0].uri);
  fs.writeFileSync(process.env.RT_SHOWN, `${lines.join("\n")}\n`);
}
