// The members of `Symbol` (019 FR-001). The rules for the names are those of `array.ts`.

export function toString(self: symbol): string {
  return `Symbol(${self.description ?? ""})`;
}

export function valueOf(self: symbol): symbol {
  return self;
}

export function toLocaleString(self: symbol): string {
  return toString(self);
}
