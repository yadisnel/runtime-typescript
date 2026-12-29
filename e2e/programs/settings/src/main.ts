// What rt.toml sets for the server reaches the program that runs (040).

let requests = 0;

/** What a search that needs over a hundred steps gives. */
function searched(): string {
  try {
    return String(new RegExp("(a+)+!").test("aaaaaaaaaaaa"));
  } catch (error) {
    return error instanceof RangeError ? String(error.code) : "another error";
  }
}

export default {
  async fetch(request: Request): Promise<Response> {
    if (request.url.endsWith("/never")) {
      await new Promise<void>(() => {});
    }
    if (request.url.includes("/inside")) {
      return new Response(new URL(request.url).search);
    }
    if (request.url.endsWith("/search")) {
      return new Response(searched());
    }
    requests += 1;
    const text = await request.text();
    return Response.json({ requests, length: text.length });
  },
};
