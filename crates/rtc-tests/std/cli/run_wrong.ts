// Wrong arguments are told with the usage, and the code is 2 (039 FR-005).
// @arg: --port
// @arg: high
// @exits: 2

import { cli } from "rt:cli";

export async function run(): Promise<string> {
  const serve = cli.command({
    name: "serve",
    description: "Serves.",
    args: { folder: { type: "string", required: true } },
    options: { port: { type: "i32", default: 3000 } },
    run: ({ options }) => console.log(String(options.port)),
  });
  await cli.run(serve);
  return "it went on";
}
