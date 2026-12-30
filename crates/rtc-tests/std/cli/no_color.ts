// `NO_COLOR` asks for plain text in a terminal too.
// @terminal: 80
// @env: TERM=xterm
// @env: NO_COLOR=1

import { style, supportsColor } from "rt:cli";

export function run(): string {
  return `${supportsColor()} ${style.red("plain")}`;
}
