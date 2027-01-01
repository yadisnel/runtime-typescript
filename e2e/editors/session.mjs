// A person with the extension: node session.mjs <folder of the extension> <folder of the project> <rt>. It prints what the
// editor would show.
import Module, { createRequire } from "node:module";
import path from "node:path";

import { editor } from "./vscode.mjs";

const PATIENCE = 30_000;
/** An import of a file that is not there yet. */
const LATE = 'import "./late.ts";\n';
const [extensionFolder, folder, program] = process.argv.slice(2);

const { module: vscode, ...own } = editor(folder, program);
const load = Module._load;
Module._load = (name, ...more) => (name === "vscode" ? vscode : load(name, ...more));
const extension = createRequire(import.meta.url)(path.join(extensionFolder, "extension.js"));

async function until(what, right) {
  const start = Date.now();
  while (!right()) {
    if (Date.now() - start > PATIENCE) {
      throw new Error(`${what}\n${own.log.join("")}`);
    }
    await new Promise((next) => setTimeout(next, 20));
  }
}

const token = { isCancellationRequested: false, onCancellationRequested: () => ({ dispose() {} }) };
const place = ({ uri, range }) => `${path.basename(uri.fsPath)}:${range.start.line + 1}`;

async function main() {
  const context = { subscriptions: [] };
  const [use, shapes] = [own.open("src/main.ts"), own.open("src/shapes.ts")];
  await extension.activate(context);
  const problems = () => own.diagnostics.get(use.uri.fsPath) ?? [];
  await until("no diagnostic comes", () => problems().length > 0);
  for (const { code, source, range } of problems()) {
    console.log(`problem ${source} ${code?.value ?? code} ${range.start.line + 1}`);
  }

  const { registerCodeActionsProvider: actions } = own.providers;
  const [wrong] = problems();
  const given = await actions.provideCodeActions(use, wrong.range, { diagnostics: [wrong] }, token);
  const fix = given.find(({ edit, isPreferred }) => edit !== undefined && isPreferred);
  own.edit(use, fix.edit.files.get(use.uri.fsPath));
  own.save(use);
  await until("the problem stays", () => problems().length === 0);
  console.log(`fixed: ${use.text.split("\n").at(-2)}`);

  const at = use.at("area(");
  const hover = await own.providers.registerHoverProvider.provideHover(use, at, token);
  console.log(`hover: ${hover.given[0].value.includes("function area(")}`);
  const definition = await own.providers.registerDefinitionProvider.provideDefinition(use, at, token);
  console.log(`definition: ${definition.map(place)}`);
  const references = own.providers.registerReferenceProvider;
  const all = await references.provideReferences(use, at, { includeDeclaration: true }, token);
  console.log(`references: ${all.map(place).sort().join(" ")}`);

  const completions = own.providers.registerCompletionItemProvider;
  const items = await completions.provideCompletionItems(use, use.at("square.size", "square.".length), token);
  console.log(`completion: ${items.map(({ label }) => label).filter((label) => label === "size")}`);

  const start = use.at("import");
  own.edit(use, [{ range: { start, end: start }, newText: LATE }]);
  await until("the file is missed", () => problems().length > 0);
  own.write("src/late.ts", "export const late = 1;\n");
  await until("the new file is not seen", () => problems().length === 0);
  own.edit(use, [{ range: { start, end: use.at("import { area") }, newText: "" }]);
  console.log("another program wrote the file: no problem");

  const renames = own.providers.registerRenameProvider;
  const { placeholder } = await renames.prepareRename(use, at, token);
  console.log(`name to change: ${placeholder}`);
  const rename = await renames.provideRenameEdits(use, at, "surface", token);
  for (const document of [use, shapes]) {
    own.edit(document, rename.files.get(document.uri.fsPath));
    own.save(document);
  }
  console.log(`renamed: ${[use, shapes].map(({ text }) => text.split("surface").length - 1)}`);
  own.edit(shapes, [{ range: { start: shapes.at("return"), end: shapes.at("return") }, newText: "    " }]);
  const format = own.providers.registerDocumentFormattingEditProvider;
  own.edit(shapes, await format.provideDocumentFormattingEdits(shapes, {}, token));
  console.log(`formatted: ${shapes.text.includes("\n  return")}`);

  await own.commands.get("rt.restart")();
  console.log(`after a restart: ${await askAgain(use, at)}`);
  await own.commands.get("rt.test")();
  console.log(`task: ${own.tasks.at(-1).given[2]}`);
  await extension.deactivate();
}

/** Where the name at a place is declared, once the server that started again answers: until then there is no answer. */
async function askAgain(document, at) {
  const start = Date.now();
  while (Date.now() - start < PATIENCE) {
    const found = await own.providers.registerDefinitionProvider.provideDefinition(document, at, token);
    if (found !== undefined) {
      return found.map(place);
    }
    await new Promise((next) => setTimeout(next, 20));
  }
  throw new Error(`no answer after it starts again\n${own.log.join("")}`);
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
  return extension.deactivate();
});
