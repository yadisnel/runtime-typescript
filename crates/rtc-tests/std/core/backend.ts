// A channel whose messages go through a server (030 FR-005), here a list that the test holds.
import { channel, type ChannelBackend } from "rt:core";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

interface Event {
  id: number;
  text: string;
}

class Server implements ChannelBackend<Event> {
  readonly said: string[] = [];
  waiting: Event[] = [];
  isLost = false;

  async publish(name: string, event: Event): Promise<void> {
    this.said.push(`${name} ${event.id}`);
    this.waiting.push(event);
  }

  async *messages(name: string): AsyncIterable<Event> {
    this.said.push(`listens to ${name}`);
    while (!this.isLost) {
      const next = this.waiting.shift();
      if (next === undefined) {
        await sleep(Duration.millis(1));
      } else {
        yield next;
      }
    }
    this.isLost = false;
    throw new Error("the connection is lost");
  }
}

export async function run(): Promise<string> {
  const server = new Server();
  const events = channel<Event>("events", { backend: server });
  const heard: string[] = [];
  events.subscribe(({ id, text }) => {
    heard.push(`${id} ${text}`);
  });
  // The same channel listens once.
  const again = channel<Event>("events", { backend: server });
  again.subscribe(({ id }) => {
    heard.push(`again ${id}`);
  });
  await events.publish({ id: 1, text: "one" });
  heard.push("published");
  await sleep(Duration.millis(10));
  server.isLost = true;
  await sleep(Duration.seconds(2));
  again.close();
  await events.publish({ id: 2, text: "two" });
  await sleep(Duration.millis(10));
  let other = "no error";
  try {
    channel<Event>("events");
  } catch (error) {
    other = error instanceof Error ? `${error.name} ${error.code ?? ""}` : other;
  }
  return [...heard, ...server.said, other].join("\n");
}
