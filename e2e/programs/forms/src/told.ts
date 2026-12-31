/** What a person does with the forms, and what the program is told of it: a line for each thing. */
export const told = `
const at = (id, page = document) => page.getElementById(id);
const next = (time) => new Promise((resolve) => setTimeout(resolve, time));
const said = JSON.parse(sessionStorage.getItem("said") ?? "[]");
const say = (what) => { said.push(what); sessionStorage.setItem("said", JSON.stringify(said)); };
const tell = () => fetch("/seen", { method: "POST", body: said.join("\\n") });
const until = async (right, what) => {
  for (let tries = 0; !right(); tries += 1) {
    if (tries > 1000) { throw new Error("never: " + what); }
    await next(10);
  }
};
const failed = [];
addEventListener("error", (event) => failed.push(event.message));
addEventListener("unhandledrejection", (event) => failed.push("rejected " + String(event.reason)));
const ready = () => until(() => document.querySelectorAll("rt-island:not([data-r])").length === 0, "islands");
const calls = (form) => performance.getEntriesByType("resource").filter((one) => one.name === form.action).length;

const field = (form, name) => form.querySelector("[name=" + name + "]");
const fill = (form, values) => { for (const [name, value] of Object.entries(values)) { field(form, name).value = value; } };
const wrong = (form) => ["name", "email", "password"].map((name) => {
  const input = field(form, name);
  const about = (input.getAttribute("aria-describedby") ?? "").split(" ").filter((id) => id !== "");
  const texts = about.map((id) => form.ownerDocument.getElementById(id).textContent);
  return name + "=" + (name === "password" ? input.value.length : input.value) + " " + input.getAttribute("aria-invalid") + " " + texts.join(" + ");
}).join(", ");
/** The end of a submission: until then the form does not take another one. */
const free = (form) => until(() => !form.querySelector("button").disabled, "the button");
const state = (place) => place.querySelector("output").textContent;
const alertOf = (form) => form.querySelector("[role=alert]")?.textContent ?? "none";

async function called() {
  const place = at("called");
  const form = place.querySelector("form");
  const button = form.querySelector("button");
  const texts = new Set();
  new MutationObserver(() => texts.add(button.textContent + " " + button.disabled)).observe(button, { attributes: true, childList: true, characterData: true, subtree: true });
  fill(form, { name: "A", email: "bad", password: "short" });
  const before = calls(form);
  form.requestSubmit();
  form.requestSubmit();
  await until(() => state(place) === "nobody 3", "the errors");
  await next(50);
  say("calls " + (calls(form) - before) + ", button " + [...texts].join(" | "));
  say(wrong(form));
  await free(form);
  const known = at("known");
  fill(form, { name: "Ada", email: "ada@example.com", password: "correct horse" });
  form.requestSubmit();
  await until(() => at("known").textContent !== "0 ", "the loader");
  await until(() => state(place) === "Ada 1", "the value");
  say(state(place) + ", " + at("known").textContent + ", the same page " + (known === at("known")));
  say(wrong(form));
  await free(form);
  form.requestSubmit();
  await until(() => alertOf(form) !== "none", "the alert");
  say(alertOf(form) + ", " + state(place));
}

/** The form without a handler. */
async function sent() {
  const place = at("sent");
  const form = place.querySelector("form");
  const button = form.querySelector("button");
  fill(form, { name: "D", email: "ada@example.com", password: "correct horse" });
  button.click();
  await until(() => wrong(form).startsWith("name=D true"), "the errors of the form");
  say("by itself " + state(place) + ", " + wrong(form));
  await free(form);
  fill(form, { name: "Dan" });
  button.click();
  await until(() => alertOf(form) !== "none", "the alert of the form");
  say(alertOf(form) + ", " + wrong(form));
  await free(form);
  fill(form, { email: "dan@example.com" });
  button.click();
  await until(() => state(place) === "Dan 2", "the value of the form");
  await next(30);
  say(state(place) + ", " + alertOf(form) + ", " + wrong(form) + ", " + at("known").textContent);
}

/** A button sends the form to another window: this page has nothing to wait for. */
async function elsewhere() {
  const form = at("called").querySelector("form");
  const button = form.querySelector("button");
  const frame = document.createElement("iframe");
  frame.name = "other";
  frame.setAttribute("sandbox", "allow-forms allow-same-origin");
  document.body.append(frame);
  const other = document.createElement("button");
  other.formTarget = "other";
  form.append(other);
  fill(form, { name: "E", email: "bad", password: "short" });
  other.click();
  await until(() => frame.contentDocument?.querySelector("#called output") !== null && frame.contentDocument?.readyState === "complete", "the other window");
  say("elsewhere " + state(at("called", frame.contentDocument)) + ", button " + button.textContent + " " + button.disabled);
  const before = calls(form);
  form.requestSubmit(button);
  await until(() => calls(form) > before, "a call after it");
  await free(form);
  say("after it " + state(at("called")));
  other.remove();
  frame.remove();
}

async function photo() {
  const form = at("photo").closest("form");
  const files = new DataTransfer();
  files.items.add(new File([new Uint8Array(300000)], "a.bin"));
  field(form, "photo").files = files.files;
  form.requestSubmit();
  await until(() => at("size").textContent.startsWith("sea 300000 nothing"), "the photo");
  say("photo " + at("size").textContent);
}

async function values() {
  at("echo").click();
  await until(() => at("echoed").textContent !== "nothing", "the echo");
  say("echo " + at("echoed").textContent);
}

async function comments() {
  const box = at("comment");
  const all = 1000;
  const list = (name) => at(name).textContent.split(" ").filter((text) => text !== "");
  const shown = () => [...at("comments").children].map((one) => one.textContent);
  let [twice, lost, kept] = [0, 0, 0];
  const added = [];
  const check = () => {
    const now = shown();
    const [here, refused] = [new Set(now), new Set(list("refused"))];
    twice += now.length - here.size;
    lost += added.filter((text) => !refused.has(text) && !here.has(text)).length;
  };
  for (let place = 0; place < all; place += 1) {
    await until(() => added.length - list("kept").length - list("refused").length < 20, "an answer");
    box.value = "c" + place;
    added.push(box.value);
    box.form.requestSubmit();
    await null;
    await next(0);
    check();
  }
  await until(() => list("kept").length + list("refused").length === all, "the last answer");
  await next(200);
  check();
  const now = new Set(shown());
  kept = list("refused").filter((text) => now.has(text)).length;
  say("saved " + list("kept").length + ", refused " + list("refused").length + ", shown " + shown().length + ", different " + now.size);
  say("twice " + twice + ", lost " + lost + ", refused and there " + kept + ", saved and there " + list("kept").filter((text) => now.has(text)).length);
}

async function plain() {
  const frame = document.createElement("iframe");
  // It runs no script, and a form of it goes to the server.
  frame.setAttribute("sandbox", "allow-forms allow-same-origin");
  const shown = () => new Promise((resolve) => frame.addEventListener("load", resolve, { once: true }));
  frame.src = "/plain";
  const first = shown();
  document.body.append(frame);
  await first;
  const send = async (values) => {
    const form = frame.contentDocument.querySelector("form");
    fill(form, values);
    const loaded = shown();
    form.querySelector("button").click();
    await loaded;
    const page = frame.contentDocument;
    say("plain " + page.location.pathname + " " + state(page) + ", " + alertOf(page.querySelector("form")) + ", " + at("known", page).textContent + ", ready " + page.querySelectorAll("[data-r]").length);
    say(wrong(page.querySelector("form")));
  };
  await send({ name: "B", email: "bad", password: "short" });
  await send({ name: "Bea", email: "ada@example.com", password: "correct horse" });
  await send({ name: "Bea", email: "bea@example.com", password: "correct horse" });
  frame.remove();
}

async function leave() {
  const button = at("leave");
  const texts = [];
  new MutationObserver(() => texts.push(button.textContent + " at " + document.querySelector("h1").textContent)).observe(button, { childList: true, characterData: true, subtree: true });
  button.click();
  await until(() => texts.at(-1)?.startsWith("leave at left"), "the end of the call");
  say(texts.join(", ") + ", the same button " + (button === at("leave")) + ", " + location.pathname);
}

const step = sessionStorage.getItem("step") ?? "";
const go = (name) => sessionStorage.setItem("step", name);
try {
  if (step === "") {
    go("away");
    await ready();
    await called();
    await sent();
    await elsewhere();
    await photo();
    await values();
    await comments();
    await plain();
    await leave();
    go("send");
    location.assign("/");
  } else if (step === "send") {
    go("sent");
    await ready();
    const form = at("sent").querySelector("form");
    fill(form, { name: "C", email: "bad", password: "short" });
    // As before its island is ready: the browser sends it.
    form.submit();
  } else if (step === "sent") {
    go("again");
    const mark = document.querySelector("meta[name=rt-left]") !== null;
    await ready();
    const form = at("sent").querySelector("form");
    // The labels have the names of the server while nothing is written again.
    at("open").click();
    await until(() => at("later") !== null, "the component that comes later");
    say("sent " + state(at("sent")) + ", later " + at("later").textContent + ", told " + mark + ", written again " + form.querySelector("label").htmlFor.startsWith("rt-field-b"));
    say(wrong(form));
    location.reload();
  } else if (step === "again") {
    go("end");
    await ready();
    say("again " + state(at("sent")) + ", " + wrong(at("sent").querySelector("form")));
    say("errors " + failed.join("; "));
    say("end");
    await tell();
  }
} catch (error) {
  say(String(error) + " with " + [...document.querySelectorAll("output, #known")].map((one) => one.textContent).join(" | ") + " at " + location.href + " errors " + failed.join("; "));
  say("end");
  await tell();
}
`;
