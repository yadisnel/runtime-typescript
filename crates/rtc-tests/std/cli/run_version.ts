// The version of a program is that of its first command (039 FR-005).
// @exits: 0

import { cli } from "rt:cli";

export async function run(): Promise<string> {
  const inner = cli.command({ name: "inner", description: "", run: () => console.log("ran") });
  const tool = cli.command({ name: "tool", description: "", version: "2.0.1", subcommands: [inner] });
  await cli.run(tool, ["inner", "--version"]);
  return "it went on";
}
