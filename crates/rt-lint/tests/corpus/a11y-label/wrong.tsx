export const form = (
  <form>
    <input name="email" placeholder="Email" /* finds lint::a11y-label */ />
    <input type="checkbox" name="news" /* finds lint::a11y-label */ />
    <input id="age" name="age" aria-label="" /* finds lint::a11y-label */ />
    <label for="years">Age</label>
    <select name="country" /* finds lint::a11y-label */>
      <option>Spain</option>
    </select>
    <textarea name="note" /* finds lint::a11y-label */ />
  </form>
);
