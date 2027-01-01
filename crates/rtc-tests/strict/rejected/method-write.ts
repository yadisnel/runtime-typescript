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

const other = (): string => "other";
(door.close) = other;
[door.close] = [other];
({ close: door.close = other } = { close: other });
for (door.close of [other]) {
  console.log(door.close());
}
