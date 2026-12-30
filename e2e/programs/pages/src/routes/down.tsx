import { HttpError } from "rt:http";
import type { JSX } from "rt:ui";

export default function Page(): JSX.Element {
  throw new HttpError(503, "Closed today");
}
