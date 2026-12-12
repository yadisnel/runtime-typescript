class Helper {
  create(): boolean {
    return true;
  }
}

class Broken {
  made = this.helper.create();
  constructor(readonly helper: Helper) {}
}

class Statics {
  static first = 1;
  static early = Statics.later + Statics.first;
  static {
    Statics.first = Statics.later;
  }
  static later = 2;
  static deferred = () => Statics.last;
  static last = 3;
}

class Fine {
  base = 1;
  next = this.base + 1;
  constructor(readonly helper: Helper) {}
  method(): boolean {
    return this.helper.create();
  }
}

export { Broken, Statics, Fine };
