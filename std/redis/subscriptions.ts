// `subscribe` and `psubscribe` (037 FR-001).
import { bytesOver } from "../bytes/bytes.ts";
import type { Call } from "../lang/calls.ts";
import { answered, answeredNow, NEXT, redisCall, SUBSCRIBE, UNSUBSCRIBE } from "./calls.ts";
import { RedisError } from "./errors.ts";

interface Heard {
  channel: string;
  pattern: string;
  message: string;
}

function messageOf(call: Call): string {
  const length = call.numberAt(1);
  return length === 0 ? "" : bytesOver({ bytes: call.bytesAt(0), start: 0, length }).toText();
}

/** The messages of some names, until the program stops the loop or the connection is lost. */
async function* messages(client: i64, names: string[], arePatterns: boolean): AsyncIterable<Heard> {
  if (names.length === 0) {
    throw new RedisError("a subscription needs a name", "ERR_REDIS_CONFIG", "");
  }
  const asked = redisCall(SUBSCRIBE).number(client).flag(arePatterns);
  for (const name of names) {
    asked.text(name);
  }
  await answered(asked);
  const id = asked.numberAt(0);
  asked.end();
  try {
    while (true) {
      const call = await answered(redisCall(NEXT).number(client).number(id));
      if (call.numberAt(0) === 0) {
        call.end();
        return;
      }
      const heard = { channel: call.textAt(0), pattern: call.textAt(1), message: messageOf(call) };
      call.end();
      yield heard;
    }
  } finally {
    answeredNow(redisCall(UNSUBSCRIBE).number(client).number(id)).end();
  }
}

export async function* heard(client: i64, channels: string[]): AsyncIterable<
  { channel: string; message: string }
> {
  for await (const { channel, message } of messages(client, channels, false)) {
    yield { channel, message };
  }
}

export async function* heardByPattern(client: i64, patterns: string[]): AsyncIterable<
  { channel: string; pattern: string; message: string }
> {
  yield* messages(client, patterns, true);
}
