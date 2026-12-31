// The two clients of WebSocket: messages in parts, ends of every kind, and sides that wait for each other.
import { Bytes } from "rt:bytes";
import { env } from "rt:config";
import { httpClient } from "rt:http";
import { NetError } from "rt:net";
import { Duration } from "rt:time";
import { type ClientSocket, WebSocket, ws } from "rt:ws";

/** A message that is longer than this shows only its length. */
const SHOWN = 20;
/** Far more than what the system keeps for a connection: 64 MiB. */
const MESSAGES = 1024;
const MESSAGE = 65_536;

function shown(message: string | Bytes | ArrayBuffer | Blob): string {
  if (typeof message === "string") {
    return message.length > SHOWN ? `text of ${message.length}` : `text ${message}`;
  }
  if (message instanceof Blob) {
    return `blob of ${message.size}`;
  }
  const bytes = message instanceof ArrayBuffer ? Bytes.from(new Uint8Array(message)) : message;
  return bytes.length > SHOWN ? `bytes of ${bytes.length}` : `bytes ${bytes.toHex()}`;
}

/** Prints the messages until the end, and how it ends. */
async function read(socket: ClientSocket): Promise<void> {
  try {
    for await (const message of socket) {
      console.log(shown(message));
    }
    console.log("the end");
  } catch (error) {
    console.log(error instanceof NetError ? error.code : "another error");
  }
}

/** Does the same with the events of a `WebSocket`; `opened` runs when it opens. */
function listen(socket: WebSocket, opened: () => void = () => {}): Promise<void> {
  socket.binaryType = "arraybuffer";
  return new Promise((resolve) => {
    socket.onopen = opened;
    socket.onmessage = (event) => console.log(shown(event.data ?? ""));
    socket.onerror = () => console.log("error");
    socket.onclose = ({ code, reason, wasClean }) => {
      console.log(`close ${code} [${reason}] ${wasClean}`);
      resolve();
    };
  });
}

/** Messages that come in several frames, whose bytes come in several pieces. */
export async function parts(): Promise<void> {
  const url = `${env.require("SERVER")}/parts`;
  await read(await ws.connect(url));
  await listen(new WebSocket(url));
}

/** Each side ends, with a code and without a word, and two sides of rt that agree on a protocol. */
export async function endings(): Promise<void> {
  const [server, own] = [env.require("SERVER"), env.require("OWN")];
  await read(await ws.connect(`${server}/gone`));
  await listen(new WebSocket(`${server}/gone`));
  const ending = await ws.connect(`${server}/noted`);
  await ending.close(3001, "bye");
  await read(ending);
  const leaving = new WebSocket(`${server}/noted`);
  await listen(leaving, () => leaving.close(4999, "later"));

  const socket = await ws.connect(`${own}/echo`, { protocols: ["c", "b"] });
  await socket.send("é".repeat(400));
  await socket.send(Bytes.from([0, 255]));
  await socket.send("leave");
  await read(socket);
  const same = new WebSocket(`${own}/echo`, ["a"]);
  await listen(same, () => same.send("leave"));
  const large = new WebSocket(`${own}/echo`);
  await listen(large, () => large.send("x".repeat(1001)));
}

function after(millis: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, millis));
}

/** A side that does not read makes the other one wait, and nothing is lost. */
export async function waits(): Promise<void> {
  const [server, own] = [env.require("SERVER"), env.require("OWN")];
  const asks = httpClient({ allowPrivate: true, proxy: null, timeout: Duration.seconds(30) });
  const http = server.replace("ws:", "http:");

  const flood = await ws.connect(`${server}/flood`, { compress: false });
  console.log(await (await asks.get(`${http}/stuck`)).text());
  let [count, bytes] = [0, 0];
  for await (const part of flood) {
    count += 1;
    bytes += Number(part.length);
  }
  console.log(`read ${count === MESSAGES} ${bytes === MESSAGES * MESSAGE}`);

  const deaf = await ws.connect(`${server}/deaf`, { compress: false });
  const message = new Uint8Array(MESSAGE);
  let taken = 0;
  const sendAll = async (): Promise<void> => {
    for (let at = 0; at < MESSAGES; at += 1) {
      await deaf.send(message);
      taken += 1;
    }
  };
  const sending = sendAll();
  await after(1000);
  console.log(`taken all ${taken === MESSAGES}, some ${taken > 0}`);
  await asks.get(`${http}/listen`);
  await sending;
  await deaf.close();
  console.log(`sent ${taken === MESSAGES}`);

  // The server of rt has a limit for what waits: over it, the WebSocket ends.
  const late = await ws.connect(`${own}/flood`, { compress: false });
  await late.send("go");
  await after(1000);
  let came = 0;
  for await (const _ of late) {
    came += 1;
  }
  console.log(`late ${came > 0} ${came < 2000}`);
}
