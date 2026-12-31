// The function that a getter gives may be called where it is read, whatever object the getter is of.
class Bell {
  static times = 0;

  static get ring(): () => string {
    Bell.times += 1;
    return () => `static ${Bell.times}`;
  }

  get same(): Bell {
    return this;
  }

  get tone(): (note: string) => string {
    return (note) => `tone ${note}`;
  }

  play(): string {
    return this.tone("a");
  }
}

class Gong extends Bell {
  override get tone(): (note: string) => string {
    return (note) => `gong ${note}`;
  }
}

export function run(): string {
  const bells: Bell[] = [new Bell(), new Gong()];
  const tones = bells.map((bell) => bell.same.tone("b"));
  const played = bells.map((bell) => bell.play());
  return [...tones, ...played, Bell.ring(), Gong.ring()].join();
}
