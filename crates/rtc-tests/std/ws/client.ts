// @http
// `ws.connect` against the server of the test, which gives back each message.
import { Bytes } from "rt:bytes";
import { NetError } from "rt:net";
import { type ClientSocket, ws } from "rt:ws";

const SERVER = "ws://127.0.0.1:8080";
const lines: string[] = [];

async function failure(name: string, action: () => Promise<unknown>): Promise<void> {
  try {
    await action();
    lines.push(`${name}: no error`);
  } catch (error) {
    const code = error instanceof NetError ? error.code : error instanceof SyntaxError ? "SyntaxError" : "another error";
    lines.push(`${name}: ${code}`);
  }
}

async function read(socket: ClientSocket): Promise<void> {
  for await (const message of socket) {
    lines.push(typeof message === "string" ? `text ${message}` : `bytes ${message.toHex()}`);
  }
}

export async function run(): Promise<string> {
  const socket = await ws.connect(`${SERVER}/socket`, { protocols: ["a", "chat"], headers: { "x-one": "1" } });
  lines.push(`protocol ${socket.protocol}`);
  await socket.send("héllo");
  await socket.send(Bytes.from([0, 255]));
  await socket.send(new Uint8Array(0));
  await socket.send("end");
  await read(socket);
  await failure("after the end", () => socket.send("a"));
  await socket.close();
  const other = await ws.connect(`${SERVER}/socket`);
  lines.push(`protocol "${other.protocol}"`);
  await failure("a code", () => other.close(5));
  await other.send("two");
  for await (const message of other) {
    lines.push(`then ${message}`);
    if (message === "two") {
      await other.close(3000, "done");
      await failure("late", () => other.send("late"));
    }
  }
  const lost = await ws.connect(`${SERVER}/socket`);
  await lost.send("leave");
  await failure("lost", () => read(lost));
  await failure("no WebSocket", () => ws.connect(`${SERVER}/a`));
  await failure("a scheme", () => ws.connect("ftp://a/"));
  await failure("a fragment", () => ws.connect("ws://a/#b"));
  await failure("a protocol twice", () => ws.connect(SERVER, { protocols: ["a", "a"] }));
  await failure("a protocol", () => ws.connect(SERVER, { protocols: ["a b"] }));
  return lines.join("\n");
}
