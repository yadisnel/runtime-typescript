// @environment
// The type `ArrayBufferView` takes any object with its three members. What asks for a view refuses one that is none, and
// what takes a text too has the text of the object.
const fake = { buffer: new ArrayBuffer(10), byteOffset: 0, byteLength: 10 };

class Octets extends Uint8Array {}

async function told(name: string, call: () => unknown): Promise<string> {
  try {
    return `${name} ${String(await call())}`;
  } catch (error) {
    return `${name} ${error instanceof Error ? error.name : "other"}`;
  }
}

async function written(writable: WritableStream<BufferSource>, readable: ReadableStream<unknown>): Promise<void> {
  const reading = readable.getReader().read().catch(() => undefined);
  await writable.getWriter().write(fake);
  await reading;
}

async function answered(): Promise<string> {
  let how = "none";
  const stream = new ReadableStream({
    type: "bytes",
    pull(controller) {
      try {
        controller.byobRequest?.respondWithNewView(fake);
      } catch (error) {
        how = error instanceof Error ? error.name : "other";
        controller.error(new Error("stop"));
      }
    },
  });
  await stream.getReader({ mode: "byob" }).read(new Uint8Array(4)).catch(() => undefined);
  return how;
}

function queued(): boolean {
  const stream = new ReadableStream({
    type: "bytes",
    start(controller) {
      controller.enqueue(fake);
    },
  });
  return stream.locked;
}

export async function run(): Promise<string> {
  const unpacked = new TextDecoderStream();
  const packed = new CompressionStream("gzip");
  const key = await crypto.subtle.importKey("raw", new Uint8Array(16), "AES-GCM", false, ["encrypt"]);
  const all = [
    await told("read", () => new ReadableStream({ type: "bytes" }).getReader({ mode: "byob" }).read(fake)),
    await told("enqueue", queued),
    await told("respond", answered),
    await told("decode", () => new TextDecoder().decode(fake)),
    await told("decoder", () => written(unpacked.writable, unpacked.readable)),
    await told("compression", () => written(packed.writable, packed.readable)),
    await told("digest", () => crypto.subtle.digest("SHA-256", fake)),
    await told("import", () => crypto.subtle.importKey("raw", fake, "AES-GCM", false, ["encrypt"])),
    await told("encrypt", () => crypto.subtle.encrypt({ name: "AES-GCM", iv: fake }, key, new Uint8Array(1))),
    await told("random", () => crypto.getRandomValues(fake)),
    await told("blob", () => new Blob(["a ", fake, new Uint8Array([33])]).text()),
    await told("response", () => new Response(fake).text()),
    await told("type", () => new Response(fake).headers.get("content-type")),
    await told("size", () => new ByteLengthQueuingStrategy({ highWaterMark: 1 }).size(fake)),
    await told("real", () => new TextDecoder().decode(new DataView(new Uint8Array([104, 105]).buffer))),
    await told("subclass", () => new TextDecoder().decode(Octets.of(104, 111))),
    await told("parts", () => new Blob([new Octets([104]), new DataView(new Uint8Array([111]).buffer)]).text()),
  ];
  return all.join("\n");
}
