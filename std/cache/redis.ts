// The tags of `rt:cache` between the processes that share a Redis or a Valkey (066 FR-004): `[cache] backend = "redis"`.
// @internal

import { get as variable } from "../config/env.ts";
import { channels, connect } from "../redis/connect.ts";
import { join } from "./peers.ts";

join(channels(connect(variable("REDIS_URL"))));
