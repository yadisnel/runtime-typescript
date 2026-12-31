// Calls the function of each module that it is given, as `<module>#<name>` or `<module>#<name>#<props in JSON>`, and prints
// a line of JSON with what it returns or the code of what it throws. A page without islands is around them.
globalThis.document = {
  readyState: "complete",
  documentElement: {},
  addEventListener() {},
  querySelector: () => null,
  querySelectorAll: () => [],
};

// Every browser has these two since 2025, and this version of Node.js does not.
Uint8Array.fromHex ??= (text) => Uint8Array.from(Buffer.from(text, "hex"));
Uint8Array.prototype.toHex ??= function () {
  return Buffer.from(this).toString("hex");
};

for (const place of process.argv.slice(2)) {
  const [module, name, props = "null"] = place.split("#");
  let line;
  try {
    const loaded = await import(`./${module}`);
    line = { gave: await loaded[name](JSON.parse(props)) };
  } catch (error) {
    line = { threw: error.code ?? String(error.stack) };
  }
  console.log(JSON.stringify(line));
}
