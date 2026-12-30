// `Blob`, `File` and `FormData` (021 FR-008).
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

const show = (value: FormDataEntryValue | null): string =>
  value instanceof File ? `${value.name}:${value.type}:${value.size}` : String(value);

export async function run(): Promise<string> {
  const blob = new Blob(["añ", new Uint8Array([98, 99]), new Blob(["d"]), new Uint8Array([101]).buffer], {
    type: "Text/Plain",
  });
  out(blob.size, blob.type, await blob.text());
  out(await blob.bytes(), (await blob.arrayBuffer()).byteLength);
  const part = blob.slice(-3, -1, "x/y");
  out(part.size, part.type, await part.text(), blob.slice(4, 2).size, blob.slice().size);
  let size = 0;
  for await (const chunk of blob.stream()) {
    size += chunk.length;
  }
  out(size, new Blob([], { type: "a\u00f1" }).type === "", new Blob().size);

  const file = new File(["abc"], "a.txt", { type: "text/plain", lastModified: 12 });
  out(file.name, file.lastModified, file.size, file instanceof Blob, await file.text());

  const form = new FormData();
  form.append("a", "1");
  form.append("b", file);
  form.append("a", "2");
  form.append("c", new Blob(["x"]), "c.bin");
  out(form.get("a"), form.getAll("a").length, form.has("z"), form.get("z"));
  out(show(form.get("b")), show(form.get("c")), form.get("b") === file);
  form.set("a", "3");
  form.set("d", new Blob(["yy"], { type: "t/u" }));
  for (const [name, value] of form) {
    out(name, show(value));
  }
  form.delete("a");
  out([...form.keys()].join(), [...form.values()].map(show).join());
  form.forEach((value, name) => out("each", name, show(value)));

  const sent = new FormData();
  sent.append('q"\n', "one\ntwo");
  sent.append("file", file);
  const response = new Response(sent);
  const type = response.headers.get("content-type") ?? "";
  out(type.startsWith("multipart/form-data; boundary="));
  const back = await response.formData();
  for (const [name, value] of back) {
    out(JSON.stringify(name), JSON.stringify(value instanceof File ? await value.text() : value), show(value).length);
  }
  const plain = new Response(new URLSearchParams([["a", "1 2"], ["b", "ñ"]]));
  const read = await plain.formData();
  out(read.get("a"), read.get("b"));
  try {
    await new Response("no form", { headers: { "content-type": "multipart/form-data; boundary=x" } }).formData();
  } catch (error) {
    out(error instanceof TypeError);
  }
  return lines.join("\n");
}
