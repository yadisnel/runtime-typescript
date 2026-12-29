// What the update and the test of a loop assign holds at the start of its next turn, as what its body assigns does.
interface Link {
  name: string;
  next: Link | null;
}

declare function following(): Link | null;

export function updated(start: Link): string[] {
  const names: string[] = [];
  for (let link: Link | null = start; ; link = link.next) {
    names.push(link.name);
  }
}

export function tested(start: Link): number {
  let count = 0;
  for (let link: Link | null = start; link !== null; link = link.next) {
    count += link.name.length;
  }
  let after: Link | null = start;
  while (count > 0 && (after = following()) === null) {
    count -= 1;
  }
  return after.name.length;
}

export function assignedInTest(start: Link): void {
  let link: Link | null = start;
  while (link.name !== "" && (link = link.next) !== null) {
    link.name = "";
  }
  let other: Link | null = start;
  while (other.name !== "" || (other = other.next) !== null) {
    other.name = "";
  }
}

export function counted(): number {
  let total = 0;
  for (let at: number | undefined = 0; at < 3; at++) {
    total += at;
  }
  for (let at: number | undefined = 0; at < 3; at += 1) {
    total += at;
  }
  for (let at: bigint | null = 0n; at < 3n; at *= 2n) {
    total += 1;
  }
  for (let text: string | null = ""; text.length < 3; text += "a") {
    total += text.length;
  }
  return total;
}

export function repeated(start: Link): number {
  let count = 0;
  let link: Link | null = start;
  do {
    count += link.name.length;
    link = link.next;
  } while (link !== null);
  let other: Link | null = start;
  do {
    count += other.name.length;
    other = other.next;
  } while (count < 9);
  let skipped: Link | null = start;
  do {
    if (skipped.name === "") {
      skipped = skipped.next;
      continue;
    }
    skipped = null;
  } while (skipped);
  return count;
}

export function eitherAssigns(start: Link, last: Link | null): string {
  let link: Link | null = start;
  if (link.name !== "" || (link = link.next) !== null) {
    return link.name;
  }
  let other: Link | null = last;
  if (other !== null || (other = following()) !== null) {
    return other.name;
  }
  let third: Link | null = start;
  if (third.name !== "" && (third = following()) !== null) {
    return third.name;
  }
  return third.name + other.name;
}
