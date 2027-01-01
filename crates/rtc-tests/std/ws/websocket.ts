// @http
// `WebSocket`, against the server of the test.
import { WebSocket } from "rt:ws";

const PLACE = "127.0.0.1:8080";
const lines: string[] = [];

function thrown(name: string, action: () => void): void {
  try {
    action();
    lines.push(`${name}: nothing`);
  } catch (error) {
    lines.push(`${name}: ${error instanceof DOMException ? error.name : "another error"}`);
  }
}

/** Notes the events of a WebSocket until its end. */
function noted(socket: WebSocket): Promise<void> {
  return new Promise((resolve) => {
    socket.onerror = () => lines.push(`error ${socket.readyState}`);
    socket.addEventListener("close", (event) => {
      if (event instanceof CloseEvent) {
        const { code, reason, wasClean, isTrusted } = event;
        lines.push(`close ${code} [${reason}] ${wasClean} ${isTrusted} ${socket.readyState}`);
      }
      resolve();
    });
  });
}

function shown(data: string | ArrayBuffer): string {
  return typeof data === "string" ? data : `[${new Uint8Array(data).join(" ")}]`;
}

/** What comes after `action`, which sends a message that comes back. */
async function returned(socket: WebSocket, action: () => void): Promise<string> {
  const data = await new Promise<unknown>((resolve) => {
    socket.onmessage = (event) => resolve(event.data);
    action();
  });
  if (data instanceof Blob) {
    return `Blob ${data.size} [${data.type}] ${shown(await data.arrayBuffer())}`;
  }
  return data instanceof ArrayBuffer ? `ArrayBuffer ${shown(data)}` : `${typeof data}`;
}

/** Bytes come as a `Blob` until the program asks for an `ArrayBuffer`, and go from every kind of value. */
async function binary(): Promise<void> {
  const socket = new WebSocket(`ws://${PLACE}/socket`);
  await new Promise<void>((resolve) => {
    socket.onopen = () => resolve();
  });
  const bytes = new Uint8Array([1, 2, 3, 4]);
  lines.push(`${socket.binaryType} ${await returned(socket, () => socket.send(bytes.buffer))}`);
  const blob = new Blob([bytes, "é"]).slice(2);
  lines.push(await returned(socket, () => {
    socket.send(blob);
    lines.push(`waiting ${socket.bufferedAmount}`);
  }));
  lines.push(await returned(socket, () => socket.send(new Blob())));
  socket.binaryType = "arraybuffer";
  const view = new DataView(bytes.buffer, 1, 2);
  lines.push(`${socket.binaryType} ${await returned(socket, () => socket.send(view))}`);
  lines.push(await returned(socket, () => socket.send(new Uint16Array([513]))));
  const fake = { buffer: bytes.buffer, byteOffset: 0, byteLength: 4 };
  lines.push(`no view: ${await returned(socket, () => socket.send(fake))}`);
  const end = noted(socket);
  socket.close();
  await end;
}

async function spoken(): Promise<void> {
  const socket = new WebSocket(`http://${PLACE}/socket`, ["other", "chat"]);
  socket.binaryType = "arraybuffer";
  lines.push(`${socket.url.replace(PLACE, "server")} ${socket.readyState} [${socket.protocol}]`);
  lines.push(Object.prototype.toString.call(socket));
  thrown("too soon", () => socket.send("a"));
  socket.onopen = (event) => {
    lines.push(`${event.type} ${socket.readyState} ${socket.protocol} ${socket.extensions}`);
    socket.send(new Uint8Array([1, 2]));
  };
  socket.onmessage = (event) => {
    const data = event.data instanceof Blob ? "a Blob" : event.data ?? "";
    lines.push(`message ${shown(data)} ${event.origin.replace(PLACE, "server")} ${event.isTrusted}`);
    if (typeof data !== "string") {
      socket.send("two");
    } else if (data === "last") {
      socket.send("end");
    }
  };
  await noted(socket);
  socket.send("é");
  lines.push(`after the end: ${socket.bufferedAmount}`);
  socket.close();
}

async function endings(): Promise<void> {
  const lost = new WebSocket(`ws://${PLACE}/socket`);
  lost.onopen = () => lost.send("leave");
  await noted(lost);
  await noted(new WebSocket(`ws://${PLACE}/a`));
  const closed = new WebSocket(`ws://${PLACE}/socket`);
  closed.onopen = () => {
    closed.close(3000, "enough");
    lines.push(`closing ${closed.readyState}`);
  };
  await noted(closed);
  const reasoned = new WebSocket(`ws://${PLACE}/socket`);
  reasoned.onopen = () => reasoned.close(undefined, "why");
  await noted(reasoned);
}

function mistakes(): void {
  for (const url of ["none", "ftp://a/", "ws://a/#b", "ws://a/#"]) {
    thrown(url, () => {
      new WebSocket(url);
    });
  }
  thrown("protocols", () => {
    new WebSocket("ws://a/", ["a", "a"]);
  });
}

async function codes(): Promise<void> {
  const socket = new WebSocket(`ws://${PLACE}/socket`);
  thrown("1001", () => socket.close(1001));
  thrown("a long reason", () => socket.close(1000, "é".repeat(62)));
  socket.onopen = () => socket.close();
  await noted(socket);
}

export async function run(): Promise<string> {
  await spoken();
  await binary();
  await endings();
  mistakes();
  await codes();
  lines.push(`${WebSocket.CONNECTING} ${WebSocket.OPEN} ${WebSocket.CLOSING} ${WebSocket.CLOSED}`);
  return lines.join("\n");
}
