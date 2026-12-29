// What rt.toml sets for the server reaches the program that runs (040).

let requests = 0;

export default {
  async fetch(request: Request): Promise<Response> {
    if (request.url.endsWith("/never")) {
      await new Promise<void>(() => {});
    }
    if (request.url.includes("/inside")) {
      return new Response(new URL(request.url).search);
    }
    requests += 1;
    const text = await request.text();
    return Response.json({ requests, length: text.length });
  },
};
