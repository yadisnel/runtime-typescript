import { middleware } from "rt:http";
import { requireKey } from "../../lib/steps.ts";

export default middleware(requireKey);
