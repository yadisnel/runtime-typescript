// `EventSource` with a server that ends and comes back, and `sseClient` from an event on.
import { env } from "rt:config";
import { EventSource, sseClient } from "rt:sse";

/** Prints the events until the server says that there are no more. */
function follow(source: EventSource): Promise<void> {
  return new Promise((resolve) => {
    source.onmessage = (event) => console.log(`event ${event.data} [${event.lastEventId}]`);
    source.onerror = () => {
      if (source.readyState === EventSource.CLOSED) {
        resolve();
      }
    };
  });
}

export async function events(): Promise<void> {
  const server = env.require("SERVER");
  await follow(new EventSource(`${server}/numbers?hold`));
  for await (const { data, id } of sseClient<i32>(`${server}/numbers`)) {
    console.log(`from the start: ${data + 1} [${id}]`);
  }
  for await (const { data, id } of sseClient<i32>(`${server}/numbers`, { lastEventId: "2" })) {
    console.log(`from 2: ${data + 1} [${id}]`);
  }
}
