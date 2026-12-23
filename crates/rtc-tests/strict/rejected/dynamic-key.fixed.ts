// milestone: M0
import { HashMap } from "rt:collections";

const visits = new HashMap<string, number>();

function visit(page: string): void {
  visits.set(page, (visits.get(page) ?? 0) + 1);
}

visit("home");
console.log(visits.get("home") ?? 0);
