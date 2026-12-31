// The errors of the browser (`client errors`): what `std/ui/client/errors.ts` sends goes to whoever observes the errors of
// the program. An application with `observability.errors.endpoint` in its `rt.toml` imports it without a word.
// @internal

import { detached } from "../lang/native.ts";
import { type BeaconLimits, pathOf, receive } from "../web/beacon_reader.ts";
import { StackError, tellAll } from "../web/insights.ts";
import { MODULE_MAPS } from "./module_maps.ts";
import { SourceMaps } from "./source_maps.ts";

export const CLIENT_ERRORS_PATH = "/_rt/client-errors";
const LIMITS: BeaconLimits = { bytes: 16_384, perMinute: 30 };
/** A line of a stack in Chromium: `at price (https://shop.example/_a/cart.js:1:20)`, or without a name and its brackets. */
const OF_CHROMIUM = /^\s*at (?:(.*) \()?([^\s()]+):(\d+):(\d+)\)?$/;
/** One in Firefox and in Safari: `price@https://shop.example/_a/cart.js:1:20`. */
const OF_OTHERS = /^([^@]*)@(\S+):(\d+):(\d+)$/;
const WITHOUT_NAME = "<anonymous>";
const maps = new SourceMaps(MODULE_MAPS);

/** What a browser sends for an error that nothing of the page catches. */
interface ClientError {
  /** The path of the page. */
  path: string;
  /** The island that it came from; empty when it is of none. */
  island: string;
  name: string;
  message: string;
  stack: string;
}

/** The file of a frame: its path when it is of this server. The query may have what is not for a tracker. */
function fileOf(address: string, own: URL): string {
  const url = URL.parse(address);
  if (url === null) {
    return address.split(/[?#]/)[0] ?? "";
  }
  return url.host === own.host ? url.pathname : `${url.origin}${url.pathname}`;
}

/** Where a frame is: in the program when the code of `file` comes from it. */
function placeOf(file: string, line: string, column: string): string {
  const written = maps.placeOf(file.slice(file.lastIndexOf("/") + 1), Number(line), Number(column));
  return written === null
    ? `${file}:${line}:${column}`
    : `${written.file}:${written.line}:${written.column}`;
}

/** The stack `text` of any browser with the form of the stacks of rt, which begin with the name and the message. */
export function stackOf({ name, message, stack }: ClientError, own: URL): string {
  const frames: string[] = [message === "" ? name : `${name}: ${message}`];
  for (const line of stack.split("\n")) {
    const parts = OF_CHROMIUM.exec(line) ?? OF_OTHERS.exec(line);
    if (parts !== null) {
      const [, called = "", address = "", row = "", column = ""] = parts;
      const place = placeOf(fileOf(address, own), row, column);
      frames.push(`    at ${called === "" ? WITHOUT_NAME : called} (${place})`);
    }
  }
  return frames.join("\n");
}

receive<ClientError>(CLIENT_ERRORS_PATH, LIMITS, (sent, ctx, patternOf) => {
  const path = pathOf(sent.path);
  detached(
    tellAll({
      error: new StackError(stackOf(sent, ctx.url)),
      request: { method: "GET", path, route: patternOf(path), traceId: ctx.traceId },
      kind: "island",
      island: sent.island,
      ip: ctx.ip,
    }),
  );
});
