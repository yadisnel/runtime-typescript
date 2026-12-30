type Held = string | number;
function caught(): number {
  let held: Held = 1;
  try {
    held = "text";
    JSON.parse("{");
    held = 2;
  } catch {
    return held + 1;
  }
  return held + 1;
}
function last(): number {
  let held: Held = "text";
  try {
    held = 7.5;
    JSON.parse("{");
    held = "again";
  } finally {
    const size: number = held.length;
  }
  return held.length;
}
function inHandler(): number {
  let held: Held = 1;
  try {
    JSON.parse("{");
  } catch {
    held = "text";
    JSON.parse("{");
    held = 2;
  } finally {
    const more: number = held + 1;
  }
  return held + 1;
}
function inner(flag: boolean): number {
  let held: Held = 1;
  try {
    if (flag) {
      held = "text";
      JSON.parse("{");
    }
    held = 2;
    try {
      held = 3;
    } catch {
      return held + 1;
    }
  } catch {
    return held + 1;
  }
  return held + 1;
}
function property(box: { held: Held }): number {
  box.held = 1;
  try {
    box.held = "text";
    JSON.parse("{");
    box.held = 2;
  } catch {
    return box.held + 1;
  }
  return box.held + 1;
}
function same(): number {
  let held: Held = 1;
  try {
    held = 2;
    JSON.parse("{");
    held = 3;
  } catch {
    return held + 1;
  }
  return held + 1;
}
type State = { tag: "one" } | { tag: "two" } | { tag: "three" };
function passedOn(): string {
  let state: State = { tag: "one" };
  try {
    state = { tag: "two" };
    try {
      state = { tag: "three" };
    } finally {
      JSON.parse("{");
    }
  } catch {
    if (state.tag !== "one" && state.tag !== "two") {
      return state.tag;
    }
  }
  return "";
}
