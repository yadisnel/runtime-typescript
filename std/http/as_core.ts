// Work that belongs to the core although a request asks for it. The operations of the code of a request end with it (010),
// and so do those of the promises and the timers that the code makes. What this loop calls is code of the core.
import { unattended } from "../web/unattended.ts";

const asked: (() => void)[] = [];
let change = Promise.withResolvers<void>();

async function serve(): Promise<void> {
  while (true) {
    await change.promise;
    change = Promise.withResolvers<void>();
    for (const f of asked.splice(0, asked.length)) {
      f();
    }
  }
}

unattended(serve());

/** Calls `f`, which does not throw, soon and as code of the core. */
export function asCore(f: () => void): void {
  asked.push(f);
  change.resolve();
}
