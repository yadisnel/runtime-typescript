// `ws.share`: the topics go through a server, here a list that the test holds. Two processes: `e2e/tests/services.rs`.
import { Bytes } from "rt:bytes";
import type { ChannelBackend } from "rt:core";
import { msgpack } from "rt:encoding";
import { type TopicMessage, ws } from "rt:ws";

class Server implements ChannelBackend<TopicMessage> {
  readonly said: string[] = [];

  async publish(name: string, message: TopicMessage): Promise<void> {
    const { topic, data } = msgpack.decode<TopicMessage>(msgpack.encode(message));
    this.said.push(`${name} ${topic} ${typeof data === "string" ? data : data.toHex()}`);
  }

  async *messages(name: string): AsyncIterable<TopicMessage> {
    this.said.push(`listens to ${name}`);
  }
}

export async function run(): Promise<string> {
  const server = new Server();
  ws.share(server);
  await ws.publish("room", "ñ");
  await ws.publish("room", Bytes.from([0, 255]));
  return server.said.join("\n");
}
