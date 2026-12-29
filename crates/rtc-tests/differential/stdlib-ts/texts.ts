// The functions of `rt:text` that have a stand-in in `shims/text/`.
import { camelCase, kebabCase, pascalCase, snakeCase, StringBuilder, titleCase } from "rt:text";

const NAMES = ["", "userId", "HTTPServer2", "ǆungla straße", "año-nuevo_día", "don't stop", "  many   spaces ", "ÉCOLE d'été"];

export function run(): string {
  const lines = NAMES.map((name) =>
    [camelCase(name), kebabCase(name), pascalCase(name), snakeCase(name), titleCase(name)].join("|")
  );
  const builder = new StringBuilder();
  for (const name of NAMES) {
    builder.append(name);
  }
  lines.push(builder.toString());
  return lines.join("\n");
}

console.log(run());
