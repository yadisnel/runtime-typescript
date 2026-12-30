// What a container says of an archive that somebody uploads (061 FR-002): `rt unpack` and `rt check` run there.
import { Bytes } from "rt:bytes";
import { Duration } from "rt:time";
import { validate } from "rt:validate";

import { settings } from "../config.ts";
import { Slots } from "../lib/slots.ts";
import { busy, unprocessable } from "./problems.ts";
import { run, targets } from "./sandbox.ts";

/** What `rt unpack` prints. */
export interface Unpacked {
  name: string;
  version: string;
  description: string;
  license: string;
  repository: string;
  keywords: string[];
  rt: string;
  /** The requirements, by the names of the packages. */
  dependencies: unknown;
  readme: string;
  publisher: { repository: string; workflow: string } | null;
}

/** The checks that a core has at once. The others wait. */
const CHECKS = 2;
const PATIENCE = Duration.minutes(1);
const CHECK_TIME = Duration.minutes(4);
const ARCHIVE = "package.tar.zst";
const MANIFEST = "manifest.json";
/** Why the package is refused, for the person. */
const PROBLEM = "problem.txt";
const MAX_PROBLEM = 8_000;

const slots = new Slots(CHECKS);

/** What the manifest of an archive says, when the registry takes the package. */
export async function verified(archive: Bytes): Promise<Unpacked> {
  const [target] = targets();
  if (target === undefined) {
    throw busy("the registry checks no packages now: try again later");
  }
  const done = await slots.run(
    () =>
      run(target, {
        script: "verify",
        files: new Map([[ARCHIVE, archive]]),
        environment: [["REGISTRY", settings().builder.registry]],
        time: CHECK_TIME,
      }),
    PATIENCE.totalMillis(),
  );
  if (done === null || done.value.code === null) {
    throw busy("the registry has not checked the package in time: try again");
  }
  const { code, files, log } = done.value;
  const problem = files.get(PROBLEM)?.toText() ?? "";
  if (problem !== "") {
    throw unprocessable(problem.slice(0, MAX_PROBLEM).trim());
  }
  const manifest = files.get(MANIFEST);
  if (code !== 0 || manifest === undefined) {
    throw new Error(`the check of a package ended with ${code}: ${log}`);
  }
  return validate<Unpacked>(JSON.parse(manifest.toText(true)));
}
