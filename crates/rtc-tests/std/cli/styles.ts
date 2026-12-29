// The styles in a terminal (039 FR-006).
// @terminal: 80
// @env: TERM=xterm

import { style, supportsColor } from "rt:cli";

export function run(): string {
  const all = [
    style.bold("a"),
    style.dim("a"),
    style.italic("a"),
    style.underline("a"),
    style.red("a"),
    style.green("a"),
    style.yellow("a"),
    style.blue("a"),
    style.magenta("a"),
    style.cyan("a"),
    style.gray("a"),
    style.red(`a${style.blue("b")}c`),
    style.red(""),
  ];
  return `${supportsColor("stderr")}\n${all.map((text) => JSON.stringify(text)).join("\n")}`;
}
