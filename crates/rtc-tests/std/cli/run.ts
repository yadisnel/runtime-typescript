// A command runs with the arguments of the process and ends it (039 FR-005).
// @arg: greet
// @arg: Ana
// @arg: --times=2
// @exits: 0

import { args, cli } from "rt:cli";

const greet = cli.command({
  name: "greet",
  description: "Greets.",
  args: { name: { type: "string", required: true } },
  options: { times: { type: "i32", default: 1 } },
  run: async ({ args, options }) => {
    await Promise.resolve();
    const bar = "=".repeat(options.times);
    throwOn(args.name === "");
    console.log(`${bar} ${args.name.toUpperCase()}`);
  },
});

function throwOn(isWrong: boolean): void {
  if (isWrong) {
    throw new Error("no name");
  }
}

export async function run(): Promise<string> {
  console.log(args().join(" "));
  await cli.run(cli.command({ name: "tool", description: "", subcommands: [greet] }));
  return "it went on";
}
