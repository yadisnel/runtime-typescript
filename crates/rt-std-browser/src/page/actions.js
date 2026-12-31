// What `rt:test/browser` asks of a page: which elements a locator finds, what they are like now, and whether one of them
// can take a click or a text. Nothing here waits: Firefox runs no timer and settles no promise in a page whose
// scripts are off. A function that has to wait says for what, and the test asks again.

/** Whether `text` is what a locator asks for: the whole of a text, or a match of a pattern. */
function matches(text, { text: whole, pattern, flags }) {
  return pattern === undefined ? text === clean(whole) : new RegExp(pattern, flags.replace(/[gy]/g, "")).test(text);
}

const ownText = (element) => clean(element.innerText ?? element.textContent);

/** The text of a button without content is its value. */
const shownText = (element) =>
  element.tagName === "INPUT" && ["button", "reset", "submit"].includes(element.type)
    ? clean(element.value)
    : ownText(element);

/** The smallest elements that have a text. */
function byText(asked) {
  const isIn = (element) =>
    !["HEAD", "NOSCRIPT", "SCRIPT", "STYLE", "TEMPLATE", "TITLE"].includes(element.tagName) &&
    matches(shownText(element), asked);
  const found = [...elements(document)].filter(isIn);
  return found.filter((element) => !found.some((other) => other !== element && element.contains(other)));
}

/** The controls that a label names. */
const byLabel = (asked) =>
  [...elements(document)].filter((element) => {
    const texts = [
      ...[...element.labels ?? []].map((label) => clean(label.textContent)),
      attribute(element, "aria-label"),
      ...(named(element, "aria-labelledby").length > 0 ? [nameOf(element)] : []),
    ];
    return texts.some((text) => text !== "" && matches(text, asked));
  });

const byRole = ({ role, name }) =>
  [...elements(document)].filter((element) =>
    roleOf(element) === role && !isHidden(element) && (name === undefined || matches(nameOf(element), name))
  );

function found(query) {
  switch (query.by) {
    case "role":
      return byRole(query);
    case "label":
      return byLabel(query);
    case "text":
      return byText(query);
    default:
      return [...elements(document)].filter((element) => element.getAttribute("data-testid") === query.id);
  }
}

/** An element as a person writes it: its tag with its attributes, without what it has inside. */
function shown(element) {
  const open = element.cloneNode(false).outerHTML;
  const end = open.lastIndexOf("</");
  const tag = end > 0 ? open.slice(0, end) : open;
  return tag.length > 200 ? `${tag.slice(0, 200)}…` : tag;
}

/** What the elements of a locator are like now. The values are those of the only one. */
function state(query, name) {
  const all = found(query);
  const [element] = all;
  const base = { count: all.length, shown: all.slice(0, 5).map(shown) };
  if (all.length !== 1) {
    return base;
  }
  return {
    ...base,
    isVisible: isVisible(element),
    isFocused: element.getRootNode().activeElement === element,
    text: shownText(element),
    value: "value" in element ? String(element.value) : null,
    attribute: name === undefined ? null : element.getAttribute(name),
  };
}

/** Where each element was the last time that a test asked to click on it. */
const places = new WeakMap();
/** The milliseconds of two frames and more, at 60 a second. */
const TWO_FRAMES = 50;

/** Whether an animation that moves an element has been asked for and the browser has not begun it. */
function isAboutToMove(element) {
  return document.getAnimations().some((animation) => animation.pending && animation.effect?.target?.contains(element));
}

/**
 * Whether the browser has drawn two frames since an element came to its place. Firefox gives no frame to the script of a
 * test in a page without scripts, where only the time tells.
 */
function isDrawn(place) {
  const hasNoFrames = matchMedia("(scripting: none)").matches;
  return place.isDrawn || (hasNoFrames && performance.now() - place.since >= TWO_FRAMES);
}

/** Whether an element is where it was the last time, and the browser has drawn it there. */
function isStable(element) {
  const { x, y, width, height } = element.getBoundingClientRect();
  const place = [x, y, width, height].join(" ");
  const before = places.get(element);
  if (before?.place !== place) {
    const now = { place, isDrawn: false, since: performance.now() };
    places.set(element, now);
    // What begins to move is still in its place in the first frame.
    requestAnimationFrame(() => requestAnimationFrame(() => { now.isDrawn = true; }));
    return false;
  }
  // The browser draws no frame of a page that nobody sees.
  return document.hidden || (isDrawn(before) && !isAboutToMove(element));
}

/** The element at a point, also inside a shadow tree. */
function elementAt(x, y) {
  let at = document.elementFromPoint(x, y);
  while (at?.shadowRoot?.elementFromPoint(x, y) && at.shadowRoot.elementFromPoint(x, y) !== at) {
    at = at.shadowRoot.elementFromPoint(x, y);
  }
  return at;
}

/** Whether what is at a point is the element, something inside of it or its label. */
function isReached(element, at) {
  const labels = [...element.labels ?? []];
  for (let inside = at; inside; inside = above(inside)) {
    if (inside === element || labels.includes(inside)) {
      return true;
    }
  }
  return false;
}

/** The only element of a locator, or why there is not one yet. */
function only(query) {
  const all = found(query);
  if (all.length === 0) {
    return { wait: "nothing in the page is that" };
  }
  if (all.length > 1) {
    return { wait: `${all.length} elements are that: ${all.slice(0, 5).map(shown).join(", ")}` };
  }
  const [element] = all;
  if (!isVisible(element)) {
    return { wait: `${shown(element)} is not visible` };
  }
  return isDisabled(element) ? { wait: `${shown(element)} is disabled` } : { element };
}

/** The point to click on an element that can take the click, or why it cannot yet. */
function clickable(query) {
  const { element, wait } = only(query);
  if (wait !== undefined) {
    return { wait };
  }
  element.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
  if (!isStable(element)) {
    return { wait: `${shown(element)} moves` };
  }
  // A link of several lines has a box for each one, and the middle of all of them may be outside.
  const box = [...element.getClientRects()].find((rect) => rect.width > 0 && rect.height > 0);
  if (box === undefined) {
    return { wait: `${shown(element)} has no size` };
  }
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const at = elementAt(x, y);
  if (at === null) {
    return { wait: `${shown(element)} is outside the window` };
  }
  return isReached(element, at) ? { x, y } : { wait: `${shown(at)} is over ${shown(element)}` };
}

const TYPED = new Set(["email", "number", "password", "search", "tel", "text", "url"]);
const CHOSEN = new Set(["color", "date", "datetime-local", "month", "range", "time", "week"]);

/** Writes in a control what a person would, or tells why it cannot yet. */
function fill(query, value) {
  const { element, wait } = only(query);
  if (wait !== undefined) {
    return { wait };
  }
  const isInput = element.tagName === "INPUT" && (TYPED.has(element.type) || CHOSEN.has(element.type));
  const isText = isInput || element.tagName === "TEXTAREA";
  if (!isText && !element.isContentEditable) {
    return { error: `${shown(element)} takes no text` };
  }
  if (element.readOnly) {
    return { wait: `${shown(element)} is read-only` };
  }
  element.focus();
  if (isText) {
    // The value goes in through the element's own class: a page may watch the property of the element.
    const { prototype } = element.tagName === "TEXTAREA" ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(prototype, "value").set.call(element, value);
    if (isInput && element.value !== value) {
      return { error: `${JSON.stringify(value)} is no value of ${shown(element)}` };
    }
  } else {
    element.textContent = value;
  }
  element.dispatchEvent(new InputEvent("input", { bubbles: true, composed: true, inputType: "insertText", data: value }));
  element.dispatchEvent(new Event("change", { bubbles: true }));
  return {};
}

/** Stops what moves and hides the mark of where somebody writes, once the fonts are there, for a screenshot. */
function still() {
  // The page asks for its fonts when it is laid out, which this does.
  document.documentElement.getBoundingClientRect();
  if (document.fonts.status === "loading") {
    return { wait: "the fonts are not there yet" };
  }
  if (document.getElementById("rt-still") === null) {
    const style = document.createElement("style");
    style.id = "rt-still";
    style.textContent = "*, ::before, ::after { caret-color: transparent !important; scroll-behavior: auto !important; }";
    document.documentElement.append(style);
  }
  for (const animation of document.getAnimations()) {
    // One that never ends stays at its start.
    const isEndless = animation.effect?.getComputedTiming().endTime === Infinity;
    isEndless ? animation.cancel() : animation.finish();
  }
  return {};
}
