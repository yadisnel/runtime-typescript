// The settings of the registry. The README says what each one is for; the secrets come only from the environment.
import { config, defineConfig } from "rt:config";
import type { i32 } from "rt:num";
import type { MinLength, Url } from "rt:validate";

/** The engine of containers where the packages are checked and built for one architecture. */
interface Engine {
  /** Where the API of the Docker Engine is. Empty for an architecture that is not built. */
  url: string;
  /** In PEM: whose certificates the engine has, and those of the registry. */
  ca?: string;
  cert?: string;
  key?: string;
}

interface Settings {
  /** Where people and `rt` find the registry. */
  address: string & Url;
  /** In base64: the 32 bytes of the Ed25519 key that signs the versions. */
  signingKey: string & MinLength<1>;
  /** What the sessions and the secrets of the second factor are sealed with. */
  secret: string & MinLength<32>;
  storage: {
    /** The bucket of S3, or empty for a folder of this machine. */
    bucket: string;
    region: string;
    endpoint?: string;
    accessKeyId?: string;
    secretAccessKey?: string;
    folder: string;
  };
  github: { clientId: string; clientSecret: string };
  mail: {
    /** The server that sends the links of the sign-ins, or empty to sign in only with GitHub. */
    host: string;
    secure: "starttls" | "tls";
    user: string;
    password: string;
    /** The address that the messages come from. */
    from: string;
  };
  builder: {
    /** The image of `builder/Dockerfile`, with its digest. */
    image: string;
    /** The network of the containers, from which only the registry can be reached. */
    network: string;
    /** Where the registry is in that network. */
    registry: string;
    /** The version of `rt` that the image has. */
    toolchain: string;
    x64: Engine;
    arm64: Engine;
    /** How many builds run at once in each engine. */
    slots: i32;
  };
}

defineConfig<Settings>({
  address: { default: "http://localhost:3000" },
  signingKey: { env: "APP_SIGNING_KEY", secret: true },
  secret: { env: "APP_SECRET", secret: true },
  storage: {
    bucket: { default: "" },
    region: { default: "eu-west-1" },
    secretAccessKey: { secret: true },
    folder: { default: ".rt/objects" },
  },
  github: { clientId: { default: "" }, clientSecret: { default: "", secret: true } },
  mail: {
    host: { default: "" },
    secure: { default: "starttls" },
    user: { default: "" },
    password: { default: "", secret: true },
    from: { default: "registry@localhost" },
  },
  builder: {
    image: { default: "rt-registry-builder" },
    network: { default: "rt-registry" },
    registry: { default: "http://registry:3000" },
    toolchain: { default: "1.0.0" },
    x64: { url: { default: "" }, key: { secret: true } },
    arm64: { url: { default: "" }, key: { secret: true } },
    slots: { default: 2 },
  },
});

export function settings(): Readonly<Settings> {
  return config<Settings>();
}
