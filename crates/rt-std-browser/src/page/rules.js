// The rules of `accessibility` (055 FR-014): those of WCAG 2.2 A and AA that a program can check. Each one has the
// elements that it looks at and what is wrong with one of them; none when nothing is. The names are those of axe-core.

const FOCUSABLE = "a[href], area[href], button, input, select, textarea, summary, iframe, [tabindex], [contenteditable]";
/** The least side of what somebody taps (2.5.8), in pixels of CSS. */
const TARGET = 24;

const all = (selector) => [...elements(document)].filter((element) => element.matches(selector));
const seen = (selector) => all(selector).filter((element) => !isHidden(element));
const ofRole = (...roles) =>
  [...elements(document)].filter((element) => roles.includes(roleOf(element)) && !isHidden(element));

const unnamed = (element) => nameOf(element) === "" ? "it has no name for a screen reader" : null;

/** The attributes of ARIA that an element has. */
const aria = (element) => element.getAttributeNames().filter((name) => name.startsWith("aria-"));
const withAria = () => [...elements(document)].filter((element) => aria(element).length > 0);

const givenRoles = (element) => words(attribute(element, "role").toLowerCase()).filter((role) => role !== "");

/** The parts of a language tag that begin it: `es`, `es-ES`, `zh-Hant-TW`. */
function isLanguage(tag) {
  try {
    const locale = new Intl.Locale(tag);
    const names = new Intl.DisplayNames(["en"], { type: "language", fallback: "none" });
    return names.of(locale.language) !== undefined;
  } catch {
    return false;
  }
}

function wrongLanguage(element) {
  const tag = attribute(element, "lang");
  return isLanguage(tag) ? null : `\`${tag}\` is no language`;
}

/** The nearest element above that means something to a screen reader. */
function owner(element) {
  const id = element.id;
  const owning = id === "" ? null : document.querySelector(`[aria-owns~="${CSS.escape(id)}"]`);
  let at = owning ?? above(element);
  while (at !== null && BETWEEN.has(roleOf(at))) {
    at = above(at);
  }
  return at;
}

/** The first elements inside that mean something to a screen reader. */
function* owned(element) {
  const inside = [...(element.shadowRoot ?? element).children, ...named(element, "aria-owns")];
  for (const child of inside.filter((one) => !isHidden(one))) {
    if (BETWEEN.has(roleOf(child))) {
      yield* owned(child);
    } else {
      yield child;
    }
  }
}

function valueProblem(element, name) {
  const value = attribute(element, name);
  if (value === "") {
    return null;
  }
  if (VALUES[name] !== undefined && !words(VALUES[name]).includes(value)) {
    return `\`${name}\` is ${words(VALUES[name]).join(", ")}, not \`${value}\``;
  }
  if (NUMBERS.has(name) && !Number.isFinite(Number(value))) {
    return `\`${name}\` is a number, not \`${value}\``;
  }
  const missing = IDS.has(name)
    ? words(value).filter((id) => element.getRootNode().getElementById?.(id) === null)
    : [];
  return missing.length > 0 && missing.length === words(value).length
    ? `\`${name}\` names \`${missing.join(" ")}\`, and nothing in the page has that id`
    : null;
}

const first = (values, tell) => {
  for (const value of values) {
    const problem = tell(value);
    if (problem !== null) {
      return problem;
    }
  }
  return null;
};

function notAllowed(element) {
  const role = roleOf(element);
  return first(aria(element).filter((name) => ATTRIBUTES.has(name) && !GLOBAL.has(name)), (name) => {
    const isNative = role === "" || words(ALLOWED[role] ?? "").includes(name);
    return isNative ? null : `\`${name}\` says nothing of a \`${role}\``;
  });
}

function prohibited(element) {
  const role = roleOf(element);
  const naming = ["aria-label", "aria-labelledby"].find((name) => attribute(element, name) !== "");
  const isPlain = role === "" && ["DIV", "SPAN"].includes(element.tagName);
  return naming !== undefined && (isPlain || UNNAMED.has(role))
    ? `\`${naming}\` names nothing here: ${role === "" ? "the element has no role" : `a \`${role}\` has no name`}`
    : null;
}

function requiredAttribute(element) {
  const role = givenRoles(element)[0];
  const name = REQUIRED[role];
  if (name === undefined || element.hasAttribute(name) || ownRole(element) === role) {
    return null;
  }
  const isNative = role === "switch" && element.matches("input[type='checkbox']");
  const isClosed = role === "combobox" && element.matches("input, select");
  return isNative || isClosed ? null : `a \`${role}\` needs \`${name}\``;
}

function requiredParent(element) {
  const parents = PARENTS[givenRoles(element)[0]];
  const parent = parents === undefined ? null : owner(element);
  // A menu may have menus inside, and a tree its branches.
  const isIn = parents === undefined || parent !== null &&
      [...words(parents), givenRoles(element)[0]].includes(roleOf(parent));
  return isIn ? null : `a \`${givenRoles(element)[0]}\` goes inside a \`${words(parents).join("\` or a \`")}\``;
}

function requiredChildren(element) {
  const wanted = CHILDREN[givenRoles(element)[0]];
  if (wanted === undefined || attribute(element, "aria-busy") === "true") {
    return null;
  }
  const other = [...owned(element)].find((child) => !words(wanted).includes(roleOf(child)) && takesFocus(child));
  return other === undefined ? null : `a \`${givenRoles(element)[0]}\` has ${shown(other)} inside, which is none of its parts`;
}

/** What takes the focus inside an element that a screen reader does not tell of. */
function hiddenFocus(element) {
  const inside = [element, ...elements(element)].find((one) =>
    one.matches(FOCUSABLE) && takesFocus(one) && isVisible(one) && one.closest("[inert]") === null
  );
  return inside === undefined ? null : `${shown(inside)} takes the focus, and a screen reader does not tell of it`;
}

function nested(element) {
  const inside = [...elements(element)].find((one) => one.matches(FOCUSABLE) && takesFocus(one) && !isHidden(one));
  return inside === undefined ? null : `${shown(inside)} is inside of it, and a screen reader does not reach it`;
}

const CONTROLS = ["button", "checkbox", "img", "meter", "progressbar", "radio", "scrollbar", "slider", "switch", "tab"];

function labelProblem(element) {
  if (["button", "hidden", "image", "reset", "submit"].includes(element.type)) {
    return null;
  }
  const isNamed = nameOf(element) !== "" && nameOf(element) !== attribute(element, "placeholder");
  return isNamed || attribute(element, "aria-label") !== "" ? null : "it has no label";
}

const onlyItems = (allowed) => (element) => {
  const other = [...element.children].find((child) => !allowed.includes(child.tagName) && !["SCRIPT", "TEMPLATE"].includes(child.tagName));
  return other === undefined ? null : `${shown(other)} is directly inside of it`;
};

function autocompleteProblem(element) {
  const given = words(attribute(element, "autocomplete").toLowerCase());
  const [last] = given.at(-1) === "webauthn" ? given.slice(-2) : given.slice(-1);
  const isKnown = ["on", "off", ""].includes(last) || AUTOFILL.has(last);
  return isKnown ? null : `\`${attribute(element, "autocomplete")}\` is no value of \`autocomplete\``;
}

const AUTOFILL = new Set(words(`
  additional-name address-level1 address-level2 address-level3 address-level4 address-line1 address-line2 address-line3
  bday bday-day bday-month bday-year cc-additional-name cc-csc cc-exp cc-exp-month cc-exp-year cc-family-name
  cc-given-name cc-name cc-number cc-type country country-name current-password email family-name given-name
  honorific-prefix honorific-suffix impp language name new-password nickname one-time-code organization
  organization-title photo postal-code sex street-address tel tel-area-code tel-country-code tel-extension tel-local
  tel-local-prefix tel-local-suffix tel-national transaction-amount transaction-currency url username
`));

function viewportProblem(element) {
  const given = Object.fromEntries(
    attribute(element, "content").toLowerCase().split(/[,;]/).map((part) => part.split("=").map((side) => side.trim())),
  );
  const scale = given["maximum-scale"];
  const isFixed = ["no", "0"].includes(given["user-scalable"]) || (scale !== undefined && Number.parseFloat(scale) < 2);
  return isFixed ? "nobody can make the page twice as large" : null;
}

/** What is under the least size, unless there is room around it. */
function targetProblem(element) {
  const box = element.getBoundingClientRect();
  const isInline = getComputedStyle(element).display === "inline" && clean(element.parentElement?.textContent ?? "") !== ownText(element);
  if (!isVisible(element) || isInline || isDisabled(element) || (box.width >= TARGET && box.height >= TARGET)) {
    return null;
  }
  const centre = [box.x + box.width / 2, box.y + box.height / 2];
  const near = seen(FOCUSABLE).find((other) => {
    if (other === element || !takesFocus(other) || other.contains(element) || element.contains(other)) {
      return false;
    }
    const next = other.getBoundingClientRect();
    const isSmall = next.width < TARGET || next.height < TARGET;
    const nearest = isSmall
      ? [next.x + next.width / 2, next.y + next.height / 2]
      : [Math.min(Math.max(centre[0], next.left), next.right), Math.min(Math.max(centre[1], next.top), next.bottom)];
    const distance = Math.hypot(centre[0] - nearest[0], centre[1] - nearest[1]);
    return next.width > 0 && distance < (isSmall ? TARGET : TARGET / 2);
  });
  const size = `${Math.round(box.width)}×${Math.round(box.height)} px`;
  return near === undefined ? null : `it is ${size}, under ${TARGET}×${TARGET}, and ${shown(near)} is next to it`;
}

/** A link inside a paragraph that only its colour tells from the text. */
function linkInText(element) {
  const block = element.closest("p, li, dd, td");
  const around = block === null ? "" : clean(block.textContent).replace(ownText(element), "");
  if (!/[\p{L}\p{N}]/u.test(around) || ownText(element) === "") {
    return null;
  }
  const [own, outer] = [getComputedStyle(element), getComputedStyle(element.parentElement)];
  const looks = ["fontWeight", "fontStyle", "fontSize", "backgroundColor", "textDecorationLine", "borderBottomWidth", "borderBottomStyle"];
  const isTold = looks.some((name) => own[name] !== outer[name]);
  return isTold || ratio(colourOf(own.color), colourOf(outer.color)) >= LEAST_LARGE
    ? null
    : "only its colour tells it from the text around, with a contrast under 3:1";
}

function scrollProblem(element) {
  const style = getComputedStyle(element);
  const scrolls = (size, room, way) => element[size] > element[room] + 1 && ["auto", "scroll"].includes(style[way]);
  const isScrolled = scrolls("scrollHeight", "clientHeight", "overflowY") || scrolls("scrollWidth", "clientWidth", "overflowX");
  const reaches = () => takesFocus(element) || [...elements(element)].some((one) => one.matches(FOCUSABLE) && takesFocus(one));
  return isScrolled && isVisible(element) && !reaches() ? "nobody can scroll it with the keyboard" : null;
}

const rule = (id, criterion, level, elements, tell) => ({ id, criterion, level, elements, tell });
const always = (message) => () => message;

const RULES = [
  rule("area-alt", "2.4.4", "A", () => seen("map area[href]"), unnamed),
  rule("aria-allowed-attr", "4.1.2", "A", withAria, notAllowed),
  rule("aria-command-name", "4.1.2", "A", () => ofRole("button", "link", "menuitem").filter((one) => one.hasAttribute("role")), unnamed),
  rule("aria-deprecated-role", "4.1.2", "A", () => all("[role]"),
    (one) => OLD_ROLES.has(givenRoles(one)[0]) ? `the role \`${givenRoles(one)[0]}\` is not used any more` : null),
  rule("aria-hidden-body", "4.1.2", "A", () => all("body[aria-hidden='true']"), always("a screen reader says nothing of the page")),
  rule("aria-hidden-focus", "4.1.2", "A", () => all("[aria-hidden='true']:not(body)"), hiddenFocus),
  rule("aria-input-field-name", "4.1.2", "A",
    () => ofRole("combobox", "listbox", "searchbox", "slider", "spinbutton", "textbox").filter((one) => one.hasAttribute("role")), unnamed),
  rule("aria-meter-name", "1.1.1", "A", () => ofRole("meter"), unnamed),
  rule("aria-progressbar-name", "1.1.1", "A", () => ofRole("progressbar"), unnamed),
  rule("aria-prohibited-attr", "4.1.2", "A", withAria, prohibited),
  rule("aria-required-attr", "4.1.2", "A", () => seen("[role]"), requiredAttribute),
  rule("aria-required-children", "1.3.1", "A", () => seen("[role]"), requiredChildren),
  rule("aria-required-parent", "1.3.1", "A", () => seen("[role]"), requiredParent),
  rule("aria-roles", "4.1.2", "A", () => all("[role]"),
    (one) => givenRoles(one).length > 0 && !givenRoles(one).some((role) => ARIA_ROLES.has(role) || role.startsWith("doc-") || role.startsWith("graphics-"))
      ? `\`${attribute(one, "role")}\` is no role` : null),
  rule("aria-toggle-field-name", "4.1.2", "A",
    () => ofRole("checkbox", "menuitemcheckbox", "menuitemradio", "option", "radio", "switch").filter((one) => one.hasAttribute("role")), unnamed),
  rule("aria-tooltip-name", "4.1.2", "A", () => ofRole("tooltip"), unnamed),
  rule("aria-valid-attr", "4.1.2", "A", withAria,
    (one) => first(aria(one), (name) => ATTRIBUTES.has(name) ? null : `\`${name}\` is no attribute of ARIA`)),
  rule("aria-valid-attr-value", "4.1.2", "A", withAria, (one) => first(aria(one), (name) => valueProblem(one, name))),
  rule("autocomplete-valid", "1.3.5", "AA", () => seen("input[autocomplete], select[autocomplete], textarea[autocomplete]"), autocompleteProblem),
  rule("avoid-inline-spacing", "1.4.12", "AA", () => seen("[style]"),
    (one) => first(["line-height", "letter-spacing", "word-spacing"], (name) =>
      one.style.getPropertyPriority(name) === "important" ? `nobody can change its \`${name}\`` : null)),
  rule("blink", "2.2.2", "A", () => all("blink"), always("a text that blinks cannot be stopped")),
  rule("button-name", "4.1.2", "A", () => seen("button:not([role])"), unnamed),
  rule("bypass", "2.4.1", "A", () => window === window.top ? [document.documentElement] : [],
    () => document.querySelector("main, [role='main'], h1, h2, h3, [role='heading'], a[href^='#']") === null
      ? "the page has no `<main>`, no heading and no link that skips what every page repeats" : null),
  rule("color-contrast", "1.4.3", "AA", () => [...elements(document.body ?? document)], contrastProblem),
  rule("definition-list", "1.3.1", "A", () => seen("dl:not([role])"), onlyItems(["DD", "DIV", "DT"])),
  rule("dlitem", "1.3.1", "A", () => seen("dd:not([role]), dt:not([role])"),
    (one) => one.closest("dl") === null ? "it is not inside a `<dl>`" : null),
  rule("document-title", "2.4.2", "A", () => window === window.top ? [document.documentElement] : [],
    () => clean(document.title) === "" ? "the page has no title" : null),
  rule("duplicate-id-aria", "4.1.2", "A", () => all("[id]"), (one) => {
    const id = CSS.escape(one.id);
    const root = one.getRootNode();
    const isNamed = root.querySelector(`[aria-labelledby~="${id}"], [aria-describedby~="${id}"], [aria-controls~="${id}"], label[for="${id}"]`);
    return one.id !== "" && isNamed !== null && root.querySelector(`[id="${id}"]`) !== one
      ? `another element has the id \`${one.id}\`, and an attribute names it` : null;
  }),
  rule("form-field-multiple-labels", "3.3.2", "A", () => seen("input, select, textarea"),
    (one) => (one.labels?.length ?? 0) > 1 && attribute(one, "aria-labelledby") === "" ? "it has more than one label" : null),
  rule("frame-focusable-content", "2.1.1", "A", () => seen("iframe[tabindex^='-']"), always("the keyboard does not reach what it has inside")),
  rule("frame-title", "4.1.2", "A", () => seen("frame, iframe"), unnamed),
  rule("html-has-lang", "3.1.1", "A", () => [document.documentElement],
    (one) => attribute(one, "lang") === "" ? "the page does not say its language" : null),
  rule("html-lang-valid", "3.1.1", "A", () => all("html[lang]:not([lang=''])"), wrongLanguage),
  rule("image-alt", "1.1.1", "A", () => seen("img:not([role])"),
    (one) => one.hasAttribute("alt") || nameOf(one) !== "" ? null : "it has no `alt`"),
  rule("input-button-name", "4.1.2", "A", () => seen("input[type='button'], input[type='reset'], input[type='submit']"), (one) =>
    // Without a value the browser writes one in the buttons that send and clear a form.
    one.type !== "button" && !one.hasAttribute("value") ? null : unnamed(one)),
  rule("input-image-alt", "1.1.1", "A", () => seen("input[type='image']"),
    (one) => clean(one.alt) === "" && !hasName(one) ? "it has no `alt`" : null),
  rule("label", "4.1.2", "A", () => seen("input:not([role]), textarea:not([role])"), labelProblem),
  rule("link-in-text-block", "1.4.1", "A", () => seen("a[href]"), linkInText),
  rule("link-name", "2.4.4", "A", () => seen("a[href]:not([role])"), unnamed),
  rule("list", "1.3.1", "A", () => seen("ol:not([role]), ul:not([role])"), onlyItems(["LI"])),
  rule("listitem", "1.3.1", "A", () => seen("li:not([role])"),
    (one) => ["MENU", "OL", "UL"].includes(one.parentElement?.tagName) || roleOf(one.parentElement ?? one) === "list"
      ? null : "it is not inside a list"),
  rule("marquee", "2.2.2", "A", () => all("marquee"), always("a text that moves cannot be stopped")),
  rule("meta-refresh", "2.2.1", "A", () => all("meta[http-equiv='refresh' i]"), (one) => {
    const seconds = Number.parseInt(attribute(one, "content"), 10);
    return seconds > 0 && seconds < 72_000 ? `the page changes in ${seconds} s, and nobody can stop it` : null;
  }),
  rule("meta-viewport", "1.4.4", "AA", () => all("meta[name='viewport' i]"), viewportProblem),
  rule("nested-interactive", "4.1.2", "A", () => ofRole(...CONTROLS), nested),
  rule("no-autoplay-audio", "1.4.2", "A", () => all("audio[autoplay], video[autoplay]"),
    (one) => one.muted || one.controls || (one.duration <= 3 && !one.loop) ? null : "it sounds by itself, and nothing in the page stops it"),
  rule("object-alt", "1.1.1", "A", () => seen("object"),
    (one) => nameOf(one) === "" && clean(one.textContent) === "" ? "it has no text that says what it is" : null),
  rule("role-img-alt", "1.1.1", "A", () => seen("[role='img'], [role='image']"), unnamed),
  rule("scrollable-region-focusable", "2.1.1", "A", () => [...elements(document.body ?? document)], scrollProblem),
  rule("select-name", "4.1.2", "A", () => seen("select:not([role])"), unnamed),
  rule("server-side-image-map", "2.1.1", "A", () => seen("img[ismap]"), always("only a pointer reaches its parts")),
  rule("summary-name", "4.1.2", "A", () => seen("details > summary"),
    (one) => clean(contentName(one, new Set())) === "" && !hasName(one) ? "it has no name for a screen reader" : null),
  rule("target-size", "2.5.8", "AA", () => seen(FOCUSABLE).filter(takesFocus), targetProblem),
  rule("td-headers-attr", "1.3.1", "A", () => seen("td[headers], th[headers]"), (one) => {
    const table = one.closest("table");
    const missing = words(attribute(one, "headers")).find((id) => {
      const head = document.getElementById(id);
      return head === null || head === one || head.closest("table") !== table;
    });
    return missing === undefined ? null : `\`headers\` names \`${missing}\`, which is no cell of its table`;
  }),
  rule("valid-lang", "3.1.2", "AA", () => all("[lang]:not(html):not([lang=''])"), wrongLanguage),
  rule("video-caption", "1.2.2", "A", () => seen("video"),
    (one) => one.muted || one.querySelector("track[kind='captions']") !== null ? null : "it has no captions"),
];

/** What the rules say of the page, in the order of the rules. */
const accessibility = () =>
  RULES.flatMap(({ id, criterion, level, elements: chosen, tell }) =>
    chosen().flatMap((element) => {
      const message = tell(element);
      return message === null ? [] : [{ rule: id, criterion, level, message, element: shown(element) }];
    })
  );

return { accessibility, clickable, fill, state, still };
