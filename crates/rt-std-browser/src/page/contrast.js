// The contrast of the texts of a page (WCAG 2.2, 1.4.3), for the rules of `accessibility` (055 FR-014).

const LEAST = 4.5;
const LEAST_LARGE = 3;
/** From here on a text is large: 18 points, or 14 points when it is bold. */
const LARGE = 24;
const LARGE_BOLD = (14 * 4) / 3;
const BOLD = 700;

const canvas = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true, colorSpace: "srgb" });
const colours = new Map();

/** A colour of CSS as red, green, blue and alpha, from 0 to 1. The canvas knows every way to write one. */
function colourOf(text) {
  if (!colours.has(text)) {
    canvas.clearRect(0, 0, 1, 1);
    canvas.fillStyle = "#000";
    canvas.fillStyle = text;
    canvas.fillRect(0, 0, 1, 1);
    colours.set(text, [...canvas.getImageData(0, 0, 1, 1).data].map((value) => value / 255));
  }
  return colours.get(text);
}

const over = ([red, green, blue, alpha], below) =>
  [red, green, blue].map((value, at) => value * alpha + below[at] * (1 - alpha));

function luminance(colour) {
  const [red, green, blue] = colour.map((value) => value <= 0.040_45 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function ratio(one, two) {
  const [light, dark] = [luminance(one), luminance(two)].sort((a, b) => b - a);
  return (light + 0.05) / (dark + 0.05);
}

/** The elements painted behind a text, from the nearest. */
function behind(element) {
  const { x, y, width, height } = element.getBoundingClientRect();
  const stack = document.elementsFromPoint(x + width / 2, y + height / 2);
  const at = stack.indexOf(element);
  if (at >= 0) {
    return stack.slice(at);
  }
  const chain = [];
  for (let next = element; next !== null; next = above(next)) {
    chain.push(next);
  }
  return chain;
}

/** The colour of a page that has none: that of its scheme. */
function pageColour() {
  const schemes = getComputedStyle(document.documentElement).colorScheme.split(" ");
  const isDark = schemes.includes("dark") &&
    (!schemes.includes("light") || matchMedia("(prefers-color-scheme: dark)").matches);
  return isDark ? [0.07, 0.07, 0.07] : [1, 1, 1];
}

/** The colour behind a text; none when there is an image, whose colours the style does not tell. */
function backgroundOf(element) {
  const layers = [];
  for (const layer of behind(element)) {
    const style = getComputedStyle(layer);
    const isPicture = ["CANVAS", "IMG", "OBJECT", "PICTURE", "VIDEO"].includes(layer.tagName) || layer instanceof SVGElement;
    if (style.backgroundImage !== "none" || style.mixBlendMode !== "normal" || isPicture) {
      return null;
    }
    const colour = colourOf(style.backgroundColor);
    layers.push([...colour.slice(0, 3), colour[3] * Number(style.opacity)]);
    if (layers.at(-1)[3] === 1) {
      break;
    }
  }
  return layers.reduceRight((below, layer) => over(layer, below), pageColour());
}

/** Whether an element has a text of its own that is seen. */
const hasText = (element) =>
  [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && /[\p{L}\p{N}]/u.test(node.data));

function opacityOf(element) {
  let opacity = 1;
  for (let at = element; at !== null; at = above(at)) {
    opacity *= Number(getComputedStyle(at).opacity);
  }
  return opacity;
}

/** What is wrong with the contrast of a text; none when nothing is, or when nobody can tell. */
function contrastProblem(element) {
  const style = getComputedStyle(element);
  if (!hasText(element) || !isVisible(element) || isDisabled(element) || style.textShadow !== "none") {
    return null;
  }
  // The label of a control that is disabled is as pale as the control.
  if (element.closest("label")?.control?.matches(":disabled")) {
    return null;
  }
  const background = backgroundOf(element);
  if (background === null || style.webkitTextFillColor === "transparent") {
    return null;
  }
  const colour = colourOf(style.color);
  const alpha = colour[3] * opacityOf(element);
  // A text without a colour is hidden on purpose.
  if (alpha === 0) {
    return null;
  }
  const size = Number.parseFloat(style.fontSize);
  const isLarge = size >= LARGE || (size >= LARGE_BOLD && Number(style.fontWeight) >= BOLD);
  const least = isLarge ? LEAST_LARGE : LEAST;
  const found = ratio(over([...colour.slice(0, 3), alpha], background), background);
  return found < least ? `its contrast is ${Math.floor(found * 100) / 100}:1, and it needs ${least}:1` : null;
}
