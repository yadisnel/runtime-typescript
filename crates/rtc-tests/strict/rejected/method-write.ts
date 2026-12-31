// milestone: M0
class Door {
  close(): string {
    return "closed";
  }
}

class Gate extends Door {
  override close = (): string => "barred";
}

const door = new Door();
door.close = () => "locked";
console.log(door.close(), new Gate().close());
