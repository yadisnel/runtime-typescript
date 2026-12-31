// The causes of the error that ends a command are told too.
// @exits: 1

import { cli } from "rt:cli";

class Failure extends Error {
  override get stack(): string {
    return `Failure: ${this.message}`;
  }
}

export async function run(): Promise<string> {
  const fail = cli.command({
    name: "fail",
    description: "Fails.",
    run: () => {
      throw new Failure("no copy", { cause: new Failure("no disk") });
    },
  });
  await cli.run(fail, []);
  return "it went on";
}
