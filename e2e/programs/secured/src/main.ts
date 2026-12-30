// A server that speaks TLS and gives back what it gets.
export default {
  async fetch(request: Request): Promise<Response> {
    if (request.method === "POST") {
      return new Response(await request.bytes(), { headers: { "x-url": request.url } });
    }
    return new Response(`${request.method} ${request.url}`);
  },
};
