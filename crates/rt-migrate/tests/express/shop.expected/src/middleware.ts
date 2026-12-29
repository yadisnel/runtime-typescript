import { cors, middleware } from "rt:http";
import { onError } from "./app.ts";
import { requestId } from "./lib/steps.ts";

export default [middleware(onError), cors({ origin: ["https://shop.example.com"], credentials: true }), middleware(requestId)];
