// The verdicts of a reference validator of JSON Schema for the corpus of 048 SC-003.
//
//   node scripts/schema-verdicts.mjs <ajv-dist> <ajv-formats> <printed> [--write]
//
// <ajv-dist> and <ajv-formats> are the unpacked packages that scripts/fetch-pinned.sh downloads, and <printed> what
// crates/rtc-tests/std/validate/cross-schema.ts printed. Each of its types is a line with a name and its schema, and a
// line with a mark for each value. Prints every mark that differs from the one of Ajv and exits with 1 when there is
// any. `--write` writes cross-schema.out with the schemas printed and the marks of Ajv.
import { readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";

const [dist, formats, printed, write] = process.argv.slice(2);
if (printed === undefined) {
  console.error("usage: schema-verdicts.mjs <ajv-dist> <ajv-formats> <printed> [--write]");
  process.exit(2);
}
const require = createRequire(import.meta.url);
const Ajv = require(resolve(dist, "dist/ajv2020.bundle.js"));
const { fullFormats } = require(resolve(formats, "dist/formats.js"));

const folder = join(import.meta.dirname, "../crates/rtc-tests/std/validate");
const program = readFileSync(join(folder, "cross-schema.ts"), "utf8");
const table = program.slice(program.indexOf("  // values\n"), program.indexOf("  // end of the values"));
const values = [...table.matchAll(/^ {2}(["'])(.*)\1,$/gm)].map((row) => JSON.parse(row[2]));

const lines = readFileSync(printed, "utf8").trimEnd().split("\n");
const told = [];
let differences = 0;
for (let i = 0; i < lines.length; i += 2) {
  const space = lines[i].indexOf(" ");
  const name = lines[i].slice(0, space);
  const ajv = new Ajv({ strict: false, formats: fullFormats });
  const takes = ajv.compile(JSON.parse(lines[i].slice(space + 1)));
  const marks = values.map((value) => (takes(value) ? "y" : "n")).join("");
  values.forEach((value, at) => {
    if (marks[at] !== lines[i + 1]?.[at]) {
      differences += 1;
      console.log(`${name}: ${JSON.stringify(value)} is ${marks[at]} for Ajv and ${lines[i + 1]?.[at]} for rt`);
    }
  });
  told.push(lines[i], marks);
}
if (write === "--write") {
  writeFileSync(join(folder, "cross-schema.out"), told.join("\n"));
}
console.log(`${told.length / 2} types, ${values.length} values, ${differences} differences`);
process.exit(differences === 0 ? 0 : 1);
