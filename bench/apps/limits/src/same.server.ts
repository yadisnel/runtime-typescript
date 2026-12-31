// The query of the program: what it takes is what a query costs.
import { type Ctx, query } from "rt:http";

export const same = query((_: Ctx, value: i32) => value);
