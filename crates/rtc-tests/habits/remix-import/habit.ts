import { redirect } from "@remix-run/node";
export function loader(): Response {
  return redirect("/books");
}
