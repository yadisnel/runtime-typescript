// Several literals given for one type parameter: it is any of them, while two typed values have to agree (007 T006).

function same<T>(first: T, second: T): T {
  void second;
  return first;
}

const lists = same({ list: [null] }, { list: [1] });
const wrongLists: null = lists;
const arrays = same([null], [1]);
const wrongArrays: null = arrays;
const others = same({ width: 1 }, { height: 1 });
const width: number | undefined = others.width;
const wrongOthers: null = others;

interface Width {
  width: number;
}
interface Height {
  height: number;
}
declare const wide: Width;
declare const high: Height;
const typed = same(wide, high);
const mixed = same(wide, { height: 1 });
const nested = same({ inner: same({ left: 1 }, { right: 1 }) }, { inner: { left: 2 } });

void [wrongLists, wrongArrays, width, wrongOthers, typed, mixed, nested];

// A typed value says what the type parameter is before a literal does, wherever it is.
const later = same({ tall: 1 }, wide);
const lacking = same(wide, {});
const wider = same(wide, { width: 1, height: 1 });
void [later, lacking, wider];

// A literal with less than another lacks the rest.
const more: { width: number; height: number } = same({ width: 1, height: 1 }, { width: 2 });
const less: { width: number } = same({ width: 1, height: 1 }, { width: 2 });
void [more, less];
