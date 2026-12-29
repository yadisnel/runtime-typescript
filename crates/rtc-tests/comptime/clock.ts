// @threw: no clock
// The build has no date, and a `catch` does not hide it.
export const now = comptime(() => { try { return Date.now(); } catch { return 0; } });
