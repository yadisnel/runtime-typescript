// A server runs its migrations before it listens.

import { beforeListening } from "../http/lifecycle.ts";
import { migrateAtStart } from "./migrate.ts";

beforeListening(migrateAtStart, false);
