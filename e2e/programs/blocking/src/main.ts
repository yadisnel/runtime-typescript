// What takes long goes to the threads of the blocking pool, and the core answers others while it runs (046 FR-004,
// 051 FR-004). `/seen` says how many of them run and how many ended.
import { password } from "rt:auth";
import { Bytes } from "rt:bytes";
import { kdf, keys } from "rt:crypto";
import { image } from "rt:storage";

/** A PNG of 8 by 4. */
const DRAWING =
  "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAECAIAAAA8r+mnAAAAFElEQVR42mP4z8AAR0jM/wzUkwAAOn4f4diWpaUAAAAASUVORK5CYII=";

let running = 0;
let ended = 0;

async function work(name: string): Promise<void> {
  switch (name) {
    case "/argon2":
      await password.hash("a password");
      break;
    case "/pbkdf2":
      await kdf.pbkdf2("sha256", Bytes.from("a password"), Bytes.from("some salt"), 2_000_000, 32);
      break;
    case "/rsa":
      await keys.generateRsa(3072);
      break;
    case "/image":
      await image.transform(Bytes.from(Uint8Array.fromBase64(DRAWING)), {
        width: 3000,
        format: "png",
      });
      break;
  }
}

export default {
  async fetch(request: Request): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/seen") {
      return new Response(`${running} ${ended}`);
    }
    running += 1;
    await work(pathname);
    running -= 1;
    ended += 1;
    return new Response("done");
  },
};
