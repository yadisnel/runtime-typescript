// The overloads of a constructor against its implementation.
export class Narrower {
  constructor(size: number);
  constructor(size: string) {}
}
export class Longer {
  constructor();
  constructor(size: number) {}
}
export class Wider {
  constructor(size: number);
  constructor(size: string, more: number);
  constructor(size: number | string, more?: number) {}
}
export class Second {
  constructor(size: number);
  private constructor(size: boolean);
  constructor(readonly size: number) {}
}
