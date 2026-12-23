// What a callback gives infers the type of a promise from an object with a `then` as from a promise.
class Later {
  then<U = string, E = never>(
    ok?: ((value: string) => U | PromiseLike<U>) | null,
    _bad?: ((reason: unknown) => E | PromiseLike<E>) | null,
  ): PromiseLike<U | E> {
    return new Promise<U>((resolve) => { if (ok) resolve(ok("later")); });
  }
}
class Plain { then = 1; }
const texts: string[] = [];
const last = Promise.resolve(0).then(() => new Later()).then((name) => texts.push(name));
const failed = Promise.reject(new Error("no")).catch(() => new Later());
const text: Promise<string> = failed;
const wrong: Promise<number> = Promise.resolve(0).then(() => new Later());
const plain: Promise<Plain> = Promise.resolve(0).then(() => new Plain());
const either = Promise.resolve(0).then((n) => n > 0 ? new Later() : 5);
console.log(last, text, wrong, plain, either);
