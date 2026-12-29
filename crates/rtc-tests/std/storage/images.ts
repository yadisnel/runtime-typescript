// `image.probe` and `image.transform` (051 FR-004), from a PNG of 8 by 4 that is half red and half blue.
import { Bytes } from "rt:bytes";
import { image, StorageError } from "rt:storage";

const DRAWING =
  "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAECAIAAAA8r+mnAAAAFElEQVR42mP4z8AAR0jM/wzUkwAAOn4f4diWpaUAAAAASUVORK5CYII=";
const FORMATS = ["avif", "webp", "jpeg", "png"] as const;
const lines: string[] = [];

function show(name: string, file: Bytes): void {
  const found = image.probe(file);
  lines.push(
    `${name}: ${found === null ? "none" : `${found.format} ${found.width}x${found.height}`}`,
  );
}

async function failure(name: string, make: () => Promise<Bytes>): Promise<void> {
  try {
    show(name, await make());
  } catch (error) {
    const isOurs = error instanceof StorageError;
    lines.push(`${name}: ${isOurs ? `${error.code} ${error.message}` : String(error)}`);
  }
}

export async function run(): Promise<string> {
  const drawing = Bytes.from(Uint8Array.fromBase64(DRAWING));
  show("the drawing", drawing);
  for (const format of FORMATS) {
    show(format, await image.transform(drawing, { width: 4, format, quality: 50 }));
  }
  show("by its height", await image.transform(drawing, { height: 8 }));
  show("as it is", await image.transform(drawing, {}));
  for (const fit of ["cover", "contain", "inside"] as const) {
    show(fit, await image.transform(drawing, { width: 4, height: 4, fit }));
  }
  const small = image.transform(drawing, { width: 1 });
  const large = image.transform(drawing, { width: 100, format: "jpeg" });
  const [first, second] = await Promise.all([small, large]);
  show("two at once", first);
  show("two at once", second);
  show("a text", Bytes.from("<svg/>"));
  show("nothing", Bytes.empty());
  await failure("no image", () => image.transform(Bytes.from("text"), { width: 4 }));
  await failure("cut", () => image.transform(drawing.slice(0, 40), { width: 4 }));
  await failure("no width", () => image.transform(drawing, { width: 0 }));
  await failure("below zero", () => image.transform(drawing, { height: -1 }));
  await failure("quality", () => image.transform(drawing, { quality: 101 }));
  await failure("too large", () => image.transform(drawing, { width: 20_000 }));
  return lines.join("\n");
}
