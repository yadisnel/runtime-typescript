// The arguments of a command as values of the types of its fields (039 FR-005).
// @env: RT_TEST_REGION=eu
// @env: RT_TEST_RETRIES=many

import { cli, type CliError } from "rt:cli";
import type { Result } from "rt:result";

const deploy = cli.command({
  name: "deploy",
  description: "Deploys a service.",
  args: { service: { type: "string", required: true }, files: { type: "string[]" } },
  options: {
    replicas: { type: "i32", default: 2, short: "r" },
    size: { type: "i64" },
    ratio: { type: "f64", short: "x" },
    mode: { type: ["blue", "green"], default: "blue" },
    region: { type: "string", env: "RT_TEST_REGION" },
    force: { type: "boolean", short: "f" },
    quiet: { type: "boolean", short: "q" },
    tag: { type: "string[]", short: "t" },
  },
});

const strict = cli.command({
  name: "strict",
  description: "",
  options: {
    token: { type: "string", required: true },
    retries: { type: "i32", env: "RT_TEST_RETRIES" },
    names: { type: "string[]", required: true },
  },
});

const parent = cli.command({
  name: "parent",
  description: "",
  options: { verbose: { type: "boolean" } },
  subcommands: [deploy],
});

function shown<T>(result: Result<T, CliError>): string {
  return result.isOk() ? JSON.stringify(result.value) : result.error.problems.join(" | ");
}

function typed(argv: string[]): string {
  const { args, options } = cli.parse(deploy, argv).unwrap();
  const service: string = args.service;
  const replicas: i32 = options.replicas;
  const size: i64 | undefined = options.size;
  const mode: "blue" | "green" = options.mode;
  const tags: string[] = options.tag;
  return [service, replicas + 1, size === undefined ? "none" : size, mode, tags.length].join(" ");
}

export function run(): string {
  return [
    ["api"],
    ["api", "a", "b", "--replicas", "3", "-t", "one", "--tag=two", "-r4"],
    ["--ratio=-1.5e2", "api", "-fq", "--mode", "green", "--size", "9007199254740991"],
    ["api", "--no-force", "--region=", "--", "--mode", "-x"],
    ["api", "-x", "-2"],
    ["api", "-3"],
    [],
    ["api", "--replicas", "2147483648", "--mode=red", "--size", "9007199254740992"],
    ["api", "--ratio", "1x", "--unknown", "-z", "--force=maybe", "--replicas"],
    ["--help"],
  ].map((argv) => shown(cli.parse(deploy, argv)))
    .concat(
      shown(cli.parse(strict, [])),
      shown(cli.parse(strict, ["--token", "a", "--names", "b", "--retries", "1"])),
      shown(cli.parse(parent, ["deploy", "api"])),
      shown(cli.parse(parent, ["other"])),
      shown(cli.parse(parent, [])),
      typed(["api", "--size=5", "-t", "a"]),
      typed(["api"]),
    )
    .join("\n");
}
