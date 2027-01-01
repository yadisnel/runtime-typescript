// The accessible tree of a page: the role, the name and the state of each element, as HTML-AAM and the
// computation of accessible names 1.2 give them. `rt:test/browser` runs these files in a world of its own, which shares
// the document with the scripts of the page and nothing else. They are the body of one function.

const HEADING = /^H[1-6]$/;
const SPACES = /\s+/g;

/** The roles whose name comes from what they have inside. */
const NAMED_BY_CONTENT = new Set([
  "button", "cell", "checkbox", "columnheader", "gridcell", "heading", "link", "menuitem", "menuitemcheckbox",
  "menuitemradio", "option", "radio", "row", "rowheader", "switch", "tab", "tooltip", "treeitem",
]);

/** The roles of the elements that have the same one everywhere. */
const ROLES = {
  ADDRESS: "group", ARTICLE: "article", ASIDE: "complementary", BLOCKQUOTE: "blockquote", BUTTON: "button",
  CAPTION: "caption", CODE: "code", DATALIST: "listbox", DD: "definition", DEL: "deletion", DETAILS: "group",
  DFN: "term", DIALOG: "dialog", DT: "term", EM: "emphasis", FIELDSET: "group", FIGURE: "figure", HR: "separator",
  INS: "insertion", LI: "listitem", MAIN: "main", MATH: "math", MENU: "list", METER: "meter", NAV: "navigation",
  OL: "list", OPTGROUP: "group", OPTION: "option", OUTPUT: "status", P: "paragraph", PROGRESS: "progressbar",
  SEARCH: "search", STRONG: "strong", SUB: "subscript", SUP: "superscript", TABLE: "table", TBODY: "rowgroup",
  TEXTAREA: "textbox", TFOOT: "rowgroup", THEAD: "rowgroup", TIME: "time", TR: "row", UL: "list",
};

const INPUT_ROLES = {
  button: "button", checkbox: "checkbox", email: "textbox", image: "button", number: "spinbutton", radio: "radio",
  range: "slider", reset: "button", search: "searchbox", submit: "button", tel: "textbox", text: "textbox",
  url: "textbox",
};

const clean = (text) => text.replace(SPACES, " ").trim();

/** The element inside which one is, through the edge of a shadow tree. */
const above = (element) =>
  element.assignedSlot ?? element.parentElement ?? (element.getRootNode().host || null);

const attribute = (element, name) => (element.getAttribute(name) ?? "").trim();

/** The elements that the ids of an attribute name. */
const named = (element, name) =>
  attribute(element, name).split(SPACES).filter((id) => id !== "")
    .map((id) => element.getRootNode().getElementById?.(id)).filter((found) => found);

/** Every element of a tree in order, with those of the open shadow trees. */
function* elements(root) {
  for (const element of root.children) {
    yield element;
    if (element.shadowRoot) {
      yield* elements(element.shadowRoot);
    }
    yield* elements(element);
  }
}

const isDisplayed = (element) =>
  element.checkVisibility({ contentVisibilityAuto: false, visibilityProperty: true });

/** Whether an element is on the screen: it has a size and nothing hides it. */
function isVisible(element) {
  if (!isDisplayed(element)) {
    return false;
  }
  if (getComputedStyle(element).display === "contents") {
    return [...element.childNodes].some((node) => node instanceof Element ? isVisible(node) : clean(node.data ?? "") !== "");
  }
  const { width, height } = element.getBoundingClientRect();
  return width > 0 && height > 0;
}

/** Whether nothing tells people who use a screen reader of an element. */
function isHidden(element) {
  if (element.tagName === "AREA") {
    // A part of a map is where its image is.
    const image = document.querySelector(`img[usemap="#${CSS.escape(element.closest("map")?.name ?? "")}"]`);
    return image === null || isHidden(image);
  }
  if (!isDisplayed(element) && getComputedStyle(element).display !== "contents") {
    return true;
  }
  for (let at = element; at !== null; at = above(at)) {
    if (at.getAttribute("aria-hidden") === "true" || at.inert) {
      return true;
    }
  }
  return false;
}

/** Whether a landmark is of the page and not of a part of it. */
const isOfPage = (element) => element.closest("article, aside, main, nav, section") === null;

const hasName = (element) =>
  ["aria-label", "aria-labelledby", "title"].some((name) => attribute(element, name) !== "");

function inputRole(input) {
  const type = input.type;
  if (input.list !== null && ["email", "search", "tel", "text", "url"].includes(type)) {
    return "combobox";
  }
  return INPUT_ROLES[type] ?? "";
}

function cellRole(cell) {
  const table = cell.closest("table");
  if (cell.tagName === "TD") {
    return ["grid", "treegrid"].includes(table?.getAttribute("role")) ? "gridcell" : "cell";
  }
  if (cell.scope.startsWith("row")) {
    return "rowheader";
  }
  const isOfRow = cell.scope === "" && cell.closest("thead") === null && cell.parentElement?.querySelector("td") !== null;
  return isOfRow ? "rowheader" : "columnheader";
}

/** The role that HTML gives to an element; empty for one without a role. */
function ownRole(element) {
  const tag = element.tagName;
  if (HEADING.test(tag)) {
    return "heading";
  }
  switch (tag) {
    case "A":
    case "AREA":
      return element.hasAttribute("href") ? "link" : "";
    case "FOOTER":
      return isOfPage(element) ? "contentinfo" : "";
    case "FORM":
      return hasName(element) ? "form" : "";
    case "HEADER":
      return isOfPage(element) ? "banner" : "";
    case "IMG":
      return element.getAttribute("alt") === "" && !hasName(element) ? "presentation" : "img";
    case "INPUT":
      return inputRole(element);
    case "SECTION":
      return hasName(element) ? "region" : "";
    case "SELECT":
      return element.multiple || element.size > 1 ? "listbox" : "combobox";
    case "TD":
    case "TH":
      return cellRole(element);
    default:
      return tag.toLowerCase() === "svg" ? "img" : ROLES[tag] ?? "";
  }
}

/** The role of an element: the first of its attribute that ARIA has, or that of HTML. */
function roleOf(element) {
  const given = attribute(element, "role").toLowerCase().split(SPACES).find((role) => ARIA_ROLES.has(role));
  if (given === undefined) {
    return ownRole(element);
  }
  // What takes the focus is never a decoration.
  const isDecoration = given === "none" || given === "presentation";
  return isDecoration && takesFocus(element) ? ownRole(element) : given;
}

const isDisabled = (element) =>
  element.matches(":disabled") || element.closest("[aria-disabled='true']") !== null;

const takesFocus = (element) => element.tabIndex >= 0 && !element.matches(":disabled");

/** The text of the pseudo-element before or after an element. */
function generated(element, place) {
  const { content } = getComputedStyle(element, place);
  const texts = [];
  let depth = 0;
  for (const part of content.match(/"(?:[^"\\]|\\.)*"|[()/]/g) ?? []) {
    if (part === "(" || part === ")") {
      depth += part === "(" ? 1 : -1;
    } else if (depth > 0) {
      // What a function takes, such as the address of an image, is no text.
    } else if (part === "/") {
      // What comes now is said in the place of what was before.
      texts.length = 0;
    } else {
      texts.push(part.slice(1, -1).replace(/\\(.)/g, "$1"));
    }
  }
  return texts.join("");
}

/** What an element inside of a name says of its own value. */
function valueInside(element) {
  switch (roleOf(element)) {
    case "textbox":
    case "searchbox":
      return element.value ?? element.textContent;
    case "combobox":
    case "listbox":
      return element.tagName === "SELECT"
        ? [...element.selectedOptions].map((option) => option.label).join(" ")
        : element.value ?? "";
    case "slider":
    case "spinbutton":
      return element.getAttribute("aria-valuetext") ?? element.getAttribute("aria-valuenow") ?? element.value ?? "";
    default:
      return null;
  }
}

/** The name of what is inside an element. */
function contentName(element, seen) {
  const nodes = element.shadowRoot?.childNodes ?? (element.tagName === "SLOT" && element.assignedNodes().length > 0
    ? element.assignedNodes()
    : element.childNodes);
  let text = generated(element, "::before");
  for (const node of nodes) {
    if (node.nodeType === Node.TEXT_NODE) {
      text += node.data;
    } else if (node.nodeType === Node.ELEMENT_NODE && !isHidden(node)) {
      const inside = nameFrom(node, seen, true);
      text += getComputedStyle(node).display.startsWith("inline") ? inside : ` ${inside} `;
    }
  }
  return text + generated(element, "::after");
}

/** The name that the elements around one give it in HTML; none when they give no name. */
function nativeName(element, seen) {
  const inside = (found) => found ? nameFrom(found, seen, true) : "";
  if (element.labels?.length > 0) {
    return [...element.labels].map(inside).join(" ");
  }
  switch (element.tagName) {
    case "AREA":
    case "IMG":
      return element.alt;
    case "INPUT":
      if (element.type === "image") {
        return element.alt || element.value || "Submit";
      }
      if (["button", "reset", "submit"].includes(element.type)) {
        return element.value || { reset: "Reset", submit: "Submit" }[element.type] || "";
      }
      return "";
    case "FIELDSET":
      return inside(element.querySelector(":scope > legend"));
    case "FIGURE":
      return inside(element.querySelector(":scope > figcaption"));
    case "TABLE":
      return inside(element.caption);
    default:
      return element.tagName.toLowerCase() === "svg" ? element.querySelector(":scope > title")?.textContent ?? "" : "";
  }
}

/** The name of an element; `isInside` says that it is a part of the name of another one. */
function nameFrom(element, seen, isInside) {
  if (seen.has(element)) {
    return "";
  }
  const next = new Set(seen).add(element);
  // The ids of a name are followed once.
  const labels = seen.size === 0 ? named(element, "aria-labelledby") : [];
  if (labels.length > 0) {
    // An element may be a part of its own name.
    const partOf = (label) => attribute(label, "aria-label") || contentName(label, next) || nativeName(label, next);
    const text = clean(labels.map(partOf).join(" "));
    if (text !== "") {
      return text;
    }
  }
  const value = isInside ? valueInside(element) : null;
  if (value !== null) {
    return value;
  }
  const own = attribute(element, "aria-label") || nativeName(element, next);
  if (clean(own) !== "") {
    return own;
  }
  if (isInside || NAMED_BY_CONTENT.has(roleOf(element))) {
    const content = contentName(element, next);
    if (clean(content) !== "") {
      return content;
    }
  }
  return attribute(element, "title") || (isInside ? "" : attribute(element, "placeholder"));
}

const nameOf = (element) => clean(nameFrom(element, new Set(), false));
