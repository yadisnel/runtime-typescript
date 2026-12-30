// `formData()` of a body that arrives in pieces (021 FR-008): the same form as from the whole body, wherever it is cut.
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

const encoder = new TextEncoder();
const TYPE = "multipart/form-data; boundary=x-y";

function part(head: string, value: string): string {
  return `--x-y\r\nContent-Disposition: form-data; ${head}\r\n\r\n${value}\r\n`;
}

const FORM =
  part("name=\"a\"", "one\r\n--x-\r\n\r") +
  part("name=\"f\"; filename=\"t.txt\"\r\nContent-Type: text/plain", "\r\r\n--x\r\n-- ñ") +
  part("name=\"e\"; filename=\"none\"", "") +
  part("name=\"z\"", "last");

/** A body that gives `text` in chunks of `size` bytes. */
function pieces(text: string, size: number): ReadableStream<Uint8Array> {
  const bytes = encoder.encode(text);
  let place = 0;
  return new ReadableStream<Uint8Array>({
    pull(controller) {
      if (place >= bytes.length) {
        controller.close();
        return;
      }
      controller.enqueue(bytes.slice(place, place + size));
      place += size;
    },
  });
}

async function told(text: string, size: number, type: string = TYPE): Promise<string> {
  const response = new Response(pieces(text, size), { headers: { "content-type": type } });
  try {
    const shown: string[] = [];
    for (const [name, value] of await response.formData()) {
      shown.push(
        value instanceof File
          ? `${name}=${value.name}|${value.type}|${JSON.stringify(await value.text())}`
          : `${name}=${JSON.stringify(value)}`,
      );
    }
    return `${shown.length}: ${shown.join(" ")}`;
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

export async function run(): Promise<string> {
  const whole = await told(`${FORM}--x-y--\r\n`, 1 << 20);
  out(whole);
  const { length } = encoder.encode(FORM);
  let same = 0;
  for (let size = 1; size <= length; size += 1) {
    same += await told(`${FORM}--x-y--\r\n`, size) === whole ? 1 : 0;
  }
  out(same === length);
  for (const size of [1, 7, 1000]) {
    out(size, await told("--x-y--\r\n", size), await told(FORM, size), await told("", size));
    // The standard refuses what is after the last boundary, and Node reads the form.
    out(await told(`${FORM}--x-y--\r\nmore`, size));
    out(await told("no form", size));
    out(await told(`${FORM}--x-y--\r\n`, size, "multipart/form-data; boundary=other"));
    out(await told(`${FORM}--x-y--\r\n`, size, "multipart/form-data"));
    out(await told("--x-y\r\nContent-Type: a/b\r\n\r\nx\r\n--x-y--\r\n", size));
    out(await told("a=1&b=%C3%B1", size, "application/x-www-form-urlencoded"));
  }
  const large = "0123456789abcde\r".repeat(1 << 14);
  const response = new Response(
    pieces(`${part("name=\"l\"; filename=\"l\"", large)}--x-y--`, 4096),
    { headers: { "content-type": TYPE } },
  );
  const file = (await response.formData()).get("l");
  out(
    file instanceof File ? file.size : "no file",
    file instanceof File && await file.text() === large,
  );
  out(response.bodyUsed);
  // The other copy of the body has nobody who reads it, and the error comes.
  const twice = new Response(pieces("no form", 3), { headers: { "content-type": TYPE } });
  const copy = twice.clone();
  try {
    await copy.formData();
  } catch (error) {
    out(error instanceof TypeError, copy.bodyUsed, twice.bodyUsed);
  }
  return lines.join("\n");
}
