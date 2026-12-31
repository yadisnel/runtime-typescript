// The libraries that speak to a service, each with a real one: `/<service>/<check>` answers what the check saw. The
// servers are those of `e2e/compose.yaml`, by their names in its network.
import type { Ctx } from "rt:http";
import type { NatsClient } from "rt:nats";
import type { Redis } from "rt:redis";

import * as mailing from "./mail.ts";
import * as messaging from "./nats.ts";
import * as data from "./redis.ts";
import * as servers from "./redis_servers.ts";
import { sessions } from "./sessions.ts";
import { signIns } from "./sign_in.ts";
import * as storage from "./storage.ts";
import * as topics from "./topics.ts";

const STORAGE = new Map<string, (endpoint: string) => Promise<string[]>>([
  ["objects", storage.objects],
  ["parts", storage.parts],
  ["pages", storage.pages],
  ["signed", storage.signed],
  ["refused", storage.refused],
]);
const REDIS = new Map<string, (db: Redis) => Promise<string[]>>([
  ["strings", data.strings],
  ["collections", data.collections],
  ["streams", data.streams],
  ["together", data.together],
  ["published", data.published],
  ["errors", data.errors],
  ["figures", data.figures],
  ["sessions", sessions],
]);
const NATS = new Map<string, (client: NatsClient) => Promise<string[]>>([
  ["messages", messaging.messages],
  ["requests", messaging.requests],
  ["queues", messaging.queues],
  ["jetstream", messaging.jetstream],
  ["buckets", messaging.buckets],
  ["figures", messaging.figures],
]);

const MAIL = new Map<string, (host: string) => Promise<string[]>>([
  ["plain", mailing.plain],
  ["many", mailing.many],
  ["queued", mailing.queued],
  ["starttls", (host) => mailing.secured(host, "starttls")],
  ["tls", (host) => mailing.secured(host, "tls")],
]);

/** What `check` sees in `service`; none when there is no such check. `hosts` gives the address of a server. */
export async function answer(
  service: string,
  check: string,
  host: (name: string, port: string) => string,
): Promise<string[] | undefined> {
  if (service === "minio") {
    return await STORAGE.get(check)?.(`http://${host(service, "9000")}`);
  }
  if (service.startsWith("mailpit")) {
    return await MAIL.get(check)?.(service);
  }
  if (service === "topics") {
    return await topics.shared();
  }
  if (service === "nats") {
    const run = NATS.get(check);
    return run === undefined
      ? undefined
      : await messaging.on(`nats://${host(service, "4222")}`, run);
  }
  if (service === "redis-cluster") {
    return await servers.cluster(host(service, "7001").split(":")[0] ?? "");
  }
  if (service === "redis-sentinel") {
    return await servers.sentinel(host(service, "26379").split(":")[0] ?? "");
  }
  if (service === "dex") {
    // An issuer has one address, the same for its clients and for the browsers: the test takes it to the server.
    return await signIns("http://127.0.0.1:5556/dex");
  }
  const url = `redis://${host(service, "6379")}`;
  if (check === "users") {
    return await data.on(url, (db) => data.users(url, db));
  }
  const own = REDIS.get(check);
  return own === undefined ? undefined : await data.on(url, own);
}

await topics.share();

export default {
  async fetch(request: Request, ctx: Ctx): Promise<Response> {
    const [, service = "", check = ""] = new URL(request.url).pathname.split("/");
    if (service === "join") {
      return topics.join(ctx);
    }
    try {
      const lines = await answer(service, check, (name, port) => `${name}:${port}`);
      return lines === undefined
        ? new Response("", { status: 404 })
        : new Response(lines.join("\n"));
    } catch (error) {
      return new Response(String(error), { status: 500 });
    }
  },
};
