// A server runs its migrations before it listens (054 FR-002).

import { beforeListening } from "../http/lifecycle.ts";
import { migrateAtStart } from "./migrate.ts";

beforeListening(migrateAtStart, false);
