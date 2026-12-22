+++
severity = "error"
summary = "An application of Express is created."
help = "List the routes with `router` and start the server with `serve`, both of `rt:http`."
+++

An application of rt is a value: `router` takes the list of its routes and `serve` listens with it. A project with a folder `src/routes` needs neither, because `rt` takes the routes from the files.

```ts wrong
import express from "express";
export const app = express();
```

```ts right
import { route, router } from "rt:http";
export const app = router([route("/", { GET: () => new Response("hello") })]);
```
