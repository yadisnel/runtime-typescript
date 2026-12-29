// The help of a command, and the help of a command inside of it (039 FR-005).

import { cli, CliError } from "rt:cli";

const add = cli.command({
  name: "add",
  description: "Adds packages to the project and writes the lock file, without touching those that are already there.",
  args: {
    packages: { type: "string[]", required: true, description: "The packages, with their versions if they matter." },
  },
  options: {
    dev: { type: "boolean", short: "D", description: "For the tests alone." },
    registry: {
      type: "string",
      default: "https://registry.example/packages",
      env: "TOOL_REGISTRY",
      description: "Where the packages are read from, when it is not the registry of the project.",
    },
    "a-name-that-is-longer-than-the-column": { type: ["low", "high"], description: "A long name." },
    hidden: { type: "f64", short: "h" },
  },
  run: () => {},
});

const tool = cli.command({
  name: "tool",
  description: "A tool.",
  version: "1.2.3",
  args: { file: { type: "string" } },
  subcommands: [add, cli.command({ name: "list", description: "Lists the packages." })],
  run: () => {},
});

export function run(): string {
  let missing = "";
  try {
    cli.help(tool, ["remove"]);
  } catch (error) {
    missing = error instanceof CliError ? `${error.code} ${error.message}` : "another error";
  }
  return [cli.help(tool), cli.help(tool, ["add"]), missing].join("---\n");
}
