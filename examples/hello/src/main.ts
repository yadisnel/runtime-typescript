export default {
  async fetch(request: Request): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/") {
      return new Response("Hello, world!");
    }
    if (pathname === "/json") {
      return Response.json({ message: "Hello, world!" });
    }
    return new Response("Not found", { status: 404 });
  },
};
