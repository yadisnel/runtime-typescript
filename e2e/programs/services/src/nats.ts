// `rt:nats` against a server with JetStream.
import { Bytes } from "rt:bytes";
import { nats, type NatsClient, NatsError, type NatsMessage } from "rt:nats";
import { Duration } from "rt:time";

import { counted } from "./counted.ts";

const SHORT = Duration.millis(200);

export async function on(url: string, check: (client: NatsClient) => Promise<string[]>): Promise<
  string[]
> {
  const client = await nats.connect(url, { name: "services" });
  try {
    return await check(client);
  } finally {
    await client.close();
  }
}

async function failure(run: () => Promise<unknown>): Promise<string> {
  try {
    await run();
    return "no error";
  } catch (error) {
    return error instanceof NatsError ? error.code : String(error);
  }
}

/** The first `count` messages of `subject`, in the background; `ready` is when the server has the subscription. */
function taken(client: NatsClient, subject: string, count: number, queue?: string): Promise<
  NatsMessage[]
> {
  const messages = client.subscribe(subject, queue === undefined ? {} : { queue });
  return (async (): Promise<NatsMessage[]> => {
    const found: NatsMessage[] = [];
    for await (const message of messages) {
      found.push(message);
      if (found.length === count) {
        break;
      }
    }
    return found;
  })();
}

export async function messages(client: NatsClient): Promise<string[]> {
  const lines: string[] = [];
  const waiting = taken(client, "news.*", 3);
  await client.flush();
  client.publish("news.one", "ñ\r\n");
  client.publish("news.two", Bytes.from([0, 13, 10, 255]));
  const headers = new Headers([["x-one", "1"], ["x-two", "a"], ["x-two", "b"]]);
  client.publish("news.three", '{"id":7}', { headers, reply: "answers" });
  client.publish("other", "nobody");
  const [one, two, three] = await waiting;
  lines.push(`${one?.subject} ${JSON.stringify(one?.text())} ${one?.reply} ${two?.data.toHex()}`);
  lines.push(`${three?.json<{ id: i32 }>().id} ${three?.headers.get("x-two")} ${three?.reply}`);
  const large = "é".repeat(200_000);
  const big = taken(client, "big", 1);
  await client.flush();
  client.publish("big", large);
  lines.push(String((await big)[0]?.text() === large));
  return lines;
}

export async function requests(client: NatsClient): Promise<string[]> {
  const lines: string[] = [];
  const serving = (async (): Promise<void> => {
    for await (const message of client.subscribe("double", { max: 21 })) {
      message.respond(String(Number(message.text()) * 2));
    }
  })();
  await client.flush();
  lines.push((await client.request("double", "4")).text());
  const all = await Promise.all(
    Array.from({ length: 20 }, (_, at) => client.request("double", String(at))),
  );
  lines.push(all.map((message) => message.text()).join(" "));
  await serving;
  lines.push(await failure(() => client.request("nobody", "", { timeout: SHORT })));
  const silent = taken(client, "silent", 1);
  await client.flush();
  lines.push(await failure(() => client.request("silent", "", { timeout: SHORT })));
  const [message] = await silent;
  lines.push(String(message?.reply !== null));
  return lines;
}

export async function queues(client: NatsClient): Promise<string[]> {
  let first = 0;
  let second = 0;
  const one = (async (): Promise<void> => {
    for await (const _ of client.subscribe("work", { queue: "team" })) {
      first += 1;
    }
  })();
  const two = (async (): Promise<void> => {
    for await (const _ of client.subscribe("work", { queue: "team" })) {
      second += 1;
    }
  })();
  await client.flush();
  for (let at = 0; at < 200; at += 1) {
    client.publish("work", "");
  }
  await client.drain();
  await Promise.all([one, two]);
  return [`${first + second} ${first > 0 && second > 0}`, await failure(() => client.flush())];
}

export async function jetstream(client: NatsClient): Promise<string[]> {
  const lines: string[] = [];
  const js = client.jetstream();
  await client.request("$JS.API.STREAM.DELETE.ORDERS", "");
  const config = {
    name: "ORDERS",
    subjects: ["orders.>"],
    storage: "memory" as const,
    duplicateWindow: Duration.minutes(1),
  };
  const made = await js.addStream(config);
  lines.push(`${made.name} ${made.messages} ${made.lastSeq}`);
  await js.addStream(config);
  lines.push(await failure(() => js.addStream({ ...config, subjects: ["others"] })));
  const first = await js.publish("orders.new", "one", { msgId: "a" });
  const again = await js.publish("orders.new", "one", { msgId: "a" });
  lines.push(`${first.stream} ${first.seq} ${first.duplicate} ${again.seq} ${again.duplicate}`);
  await js.publish("orders.paid", "two", { expect: { lastSequence: 1 } });
  lines.push(await failure(() => js.publish("orders.paid", "x", { expect: { lastSequence: 1 } })));
  lines.push(await failure(() => js.publish("nowhere", "x")));
  await js.publish("orders.new", "three");

  const worker = await js.consumer("ORDERS", "worker", {
    filterSubject: "orders.new",
    ackWait: Duration.seconds(30),
  });
  for await (const message of worker.fetch({ max: 1 })) {
    lines.push(`${message.text()} ${message.seq} ${message.deliveries}`);
    message.nak();
  }
  // The server says nothing of the order between a message that comes again and a new one.
  const rest: string[] = [];
  for await (const message of worker.fetch({ max: 10, expires: SHORT })) {
    rest.push(`${message.text()} ${message.seq} ${message.deliveries}`);
    message.ack();
  }
  lines.push(...rest.sort());
  await client.flush();
  let left = 0;
  for await (const _ of worker.fetch({ expires: SHORT })) {
    left += 1;
  }
  lines.push(`left ${left}`);

  const all = await js.consumer("ORDERS", "all");
  const numbers = Array.from({ length: 300 }, (_, at) => `n${at}`);
  await Promise.all(numbers.map((name) => js.publish("orders.many", name)));
  let count = 0;
  for await (const message of all.consume()) {
    message.ack();
    count += 1;
    if (count === 303) {
      break;
    }
  }
  lines.push(`consumed ${count}`);
  const strict = await js.consumer("ORDERS", "strict", {
    filterSubject: "orders.bad",
    ackWait: SHORT,
  });
  await js.publish("orders.bad", "left");
  await js.publish("orders.bad", "ended");
  for await (const message of strict.fetch({ max: 2 })) {
    if (message.text() === "ended") {
      message.term();
    }
  }
  // Nobody acknowledged the first one, so it comes again, and the one that ended does not.
  for await (const message of strict.fetch({ max: 2, expires: Duration.seconds(1) })) {
    lines.push(`again ${message.text()} ${message.deliveries}`);
    message.ack();
  }
  lines.push(await failure(() => js.consumer("NONE", "x")));
  return lines;
}

export async function buckets(client: NatsClient): Promise<string[]> {
  const lines: string[] = [];
  await client.request("$JS.API.STREAM.DELETE.KV_settings", "");
  const bucket = await client.jetstream().kv("settings");
  lines.push(
    `${(await bucket.get("a"))?.revision ?? null} ${await bucket.put("a", "1")} ${await bucket.put("a", "2")}`,
  );
  const found = await bucket.get("a");
  lines.push(`${found?.value.toText()} ${found?.revision}`);
  lines.push(`${await bucket.create("a", "x")} ${await bucket.create("b", "1")}`);
  lines.push(`${await bucket.update("a", "3", 1)} ${await bucket.update("a", "3", 2)}`);
  await bucket.delete("b");
  lines.push(`${(await bucket.get("b"))?.revision ?? null} ${await bucket.create("b", "again")}`);
  const seen: string[] = [];
  for await (const { key, value } of bucket.watch()) {
    seen.push(`${key}=${value === null ? "deleted" : value.toText()}`);
    if (seen.length === 2) {
      await bucket.put("c.d", "new");
      await bucket.delete("a");
    }
    if (seen.length === 4) {
      break;
    }
  }
  lines.push(seen.join(" "));
  return lines;
}

export async function figures(client: NatsClient): Promise<string[]> {
  const series = [
    `rt_nats_messages_total{operation="publish"}`,
    `rt_nats_messages_total{operation="receive"}`,
    `rt_nats_messages_total{operation="request"}`,
    `rt_nats_errors_total{operation="request"}`,
    `rt_nats_request_duration_seconds_count{operation="request"}`,
  ];
  return await counted(series, async () => {
    const heard = taken(client, "figures", 2);
    await client.flush();
    client.publish("figures", "one");
    client.publish("figures", "two");
    await heard;
    await failure(() => client.request("figures.nobody", "x"));
  });
}
