// The channels between the processes that share a server (030 FR-005). `rt:redis` and `rt:nats` make them.
import { error as report } from "../lang/console.ts";
import { Duration } from "../time/duration.ts";
import { sleep } from "../timer/mod.ts";

/** Takes the messages of the channels to every process that uses the same server, the one that sends them too. */
export interface ChannelBackend<T> {
  /** Ends when the server has the message. */
  publish(channel: string, message: T): Promise<void>;
  /** The messages from now on, until the connection is lost. */
  messages(channel: string): AsyncIterable<T>;
}

const FIRST_WAIT = 1;
const LONGEST_WAIT = 30;

/** The name of a channel in the server, apart from what the program itself has there. */
export function subject(channel: string): string {
  return `rt.${channel}`;
}

/**
 * Gives each message of `channel` to `take` for as long as the process lives. After a lost connection it calls `missed`,
 * because nobody knows what came meanwhile, and connects again.
 */
export async function listen<T>(
  backend: ChannelBackend<T>,
  channel: string,
  take: (message: T) => void | Promise<void>,
  missed: () => Promise<void> = async () => {},
): Promise<void> {
  let wait = FIRST_WAIT;
  while (true) {
    try {
      for await (const message of backend.messages(channel)) {
        wait = FIRST_WAIT;
        await take(message);
      }
    } catch (error) {
      report(error);
    }
    await missed();
    await sleep(Duration.seconds(wait));
    wait = Math.min(wait * 2, LONGEST_WAIT);
  }
}
