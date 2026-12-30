import { HttpError } from "rt:http";

export function GET(): Response {
  throw new HttpError(404, "No such thing");
}
