import { route, router, serve } from "rt:http";

const app = router([route("/", { GET: () => new Response("hello") })]);

serve(app, { port: 3000 });
