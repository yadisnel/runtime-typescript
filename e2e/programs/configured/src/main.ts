// An application with settings (039, 054), which its requests read.
import { config, defineConfig } from "rt:config";

interface Settings {
  greeting: string;
  size: i32;
  token: string;
}

defineConfig<Settings>({ size: { default: 1 }, token: { default: "hidden", secret: true } });

export default {
  fetch(_request: Request): Response {
    const { greeting, size } = config<Settings>();
    return new Response(`${greeting} ${size}`);
  },
};
