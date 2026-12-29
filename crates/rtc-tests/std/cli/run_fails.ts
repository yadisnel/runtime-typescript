// A command that throws ends the process with the code 1 (039 FR-005).
// @exits: 1

import { cli, CliError } from "rt:cli";

export async function run(): Promise<string> {
  const fail = cli.command({
    name: "fail",
    description: "Fails.",
    run: async () => {
      await Promise.resolve();
      throw new CliError(["there is no disk"]);
    },
  });
  await cli.run(fail, []);
  return "it went on";
}
