// The browsers that `rt test` starts for a process of tests (055 FR-011, `contracts/api-test-process.md`). One runs while
// its connection is open, so it ends with the process whatever happens to it.

import { browserError } from "../errors.ts";
import { textAt } from "../found.ts";
import { ask } from "../service.ts";

/** What makes a browser another one. */
export interface Wanted {
  readonly engine: "chromium" | "firefox";
  readonly headless: boolean;
  readonly locale: string | undefined;
  readonly colorScheme: "light" | "dark";
  readonly javaScript: boolean;
}

interface Started {
  /** The WebSocket of its protocol. */
  readonly address: string;
  /** The script that answers for a page. */
  readonly script: string;
  /** Waits until the browser ends, and gives what it wrote. */
  readonly why: () => Promise<string>;
}

/** Asks for a browser. */
export async function started(wanted: Wanted): Promise<Started> {
  const [answer, asked] = await ask((word) => JSON.stringify({ word, ...wanted }), browserError);
  const why = async (): Promise<string> =>
    `the browser ended\n${textAt(await asked.next(), "/log")}`.trimEnd();
  return { address: textAt(answer, "/address"), script: textAt(answer, "/script"), why };
}
