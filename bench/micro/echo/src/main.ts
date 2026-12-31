// Serves one connection by writing back every byte that it reads, as `crates/rt-engine/examples/echo.rs` does without rt.
// `load.rs` measures both.
import { env } from "rt:config";
import { tcp } from "rt:net";
import { i32 } from "rt:num";

using listener = tcp.listen("127.0.0.1", i32.parse(env.require("ECHO_PORT")));
await using stream = await listener.accept();
let chunk = await stream.read();
while (chunk !== null) {
  // Each part goes back before the next one is read.
  await stream.write(chunk);
  chunk = await stream.read();
}
