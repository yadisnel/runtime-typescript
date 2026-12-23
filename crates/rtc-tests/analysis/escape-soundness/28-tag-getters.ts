// The text of an object runs the getter of its tag, which may keep the object.
const kept: Tagged[] = [];

class Tagged {
  get [Symbol.toStringTag](): string {
    kept.push(this);
    return "tagged";
  }
}

export default {
  fetch(request: Request): number {
    const tagged = new Tagged();
    const text = `${tagged}`;
    return text.length + request.url.length;
  },
};
