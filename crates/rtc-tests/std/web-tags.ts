// @environment
// The name that `Object.prototype.toString` gives to the objects of the web standards.

function tag(value: unknown): string {
  return Object.prototype.toString.call(value);
}

export function run(): string {
  const { readable, writable } = new TransformStream<string, string>();
  const controller = new AbortController();
  const values = [
    new Event("a"),
    new CustomEvent("a"),
    new MessageEvent("a"),
    new CloseEvent("a"),
    new EventTarget(),
    controller,
    controller.signal,
    new DOMException("a", "b"),
    new URL("https://example.com/"),
    new URLSearchParams(),
    new Request("https://example.com/"),
    new Response(),
    new TextEncoder(),
    new TextDecoder(),
    new TextEncoderStream(),
    new TextDecoderStream(),
    new CompressionStream("gzip"),
    new DecompressionStream("gzip"),
    readable,
    readable.getReader(),
    writable,
    writable.getWriter(),
    new TransformStream(),
    new ByteLengthQueuingStrategy({ highWaterMark: 1 }),
    new CountQueuingStrategy({ highWaterMark: 1 }),
  ];
  return values.map((value) => tag(value)).join("\n");
}
