// The scripts that complete a command (039 FR-001).

import { cli } from "rt:cli";

const tool = cli.command({
  name: "my-tool",
  description: "",
  version: "1.0.0",
  options: { quiet: { type: "boolean", description: "Don't write." } },
  subcommands: [
    cli.command({
      name: "add",
      description: "Adds: a package.",
      options: { dev: { type: "boolean" } },
    }),
  ],
});

export function run(): string {
  const shells: ("bash" | "zsh" | "fish")[] = ["bash", "zsh", "fish"];
  return shells.map((shell) => cli.completions(tool, shell)).join("---\n");
}
