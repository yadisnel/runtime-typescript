// Calls the function of a module, whose actions a server of the test answers, and prints what the server saw and what the
// function returns, a line for each. The server refuses a text that ends with `!`.
//
// Usage: node calls.mjs <module> <name>

const CONFLICT = 409;
/** How long the server takes, in milliseconds: longer than what the page does with an answer. */
const ANSWER = 20;

globalThis.document = {
  cookie: "",
  readyState: "complete",
  documentElement: {},
  addEventListener() {},
  querySelector: () => null,
  querySelectorAll: () => [],
};
globalThis.fetch = async (_url, { body }) => {
  const text = JSON.parse(body);
  console.log(`sent ${text}`);
  await new Promise((done) => setTimeout(done, ANSWER));
  console.log(`answered ${text}`);
  return text.endsWith("!")
    ? Response.json({ detail: `no ${text}` }, {
      status: CONFLICT,
      headers: { "content-type": "application/problem+json" },
    })
    : Response.json(text);
};

const [module, name] = process.argv.slice(2);
const loaded = await import(`./${module}`);
console.log(await loaded[name]());
