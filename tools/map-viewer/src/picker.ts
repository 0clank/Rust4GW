// The field that finds a map: it lists all of them, and those with the typed words while one types.

export interface Option {
  key: string;
  name: string;
  /** In smaller letters behind it, such as `area, 111 foes` */
  about: string;
  group: string;
}

/** Without accents and signs, so that `urgozs` finds Urgoz's Warren. */
const plain = (text: string) => text.normalize("NFD").replace(/[^\p{L}\p{N} ]/gu, "").toLowerCase();

/** Those with all of the words, first the ones whose name begins with what was typed. */
export function matching(options: readonly Option[], typed: string): Option[] {
  const words = plain(typed).split(" ").filter(Boolean);
  if (words.length === 0) return [...options];
  const found = options.filter(({ name, about, key }) => {
    const all = `${plain(name)} ${plain(about)} ${key}`;
    return words.every((word) => all.includes(word));
  });
  const begins = ({ name }: Option) => plain(name).startsWith(words.join(" "));
  return [...found.filter(begins), ...found.filter((one) => !begins(one))];
}

export class Picker {
  private options: Option[] = [];
  private shown: Option[] = [];
  private chosen: Option | undefined;
  /** In what is shown, for the arrow keys */
  private at = 0;

  constructor(private readonly field: HTMLInputElement, private readonly list: HTMLElement, private readonly choose: (key: string) => void) {
    field.addEventListener("focus", () => {
      field.select();
      this.open("");
    });
    // A click into the field that has the focus already
    field.addEventListener("click", () => {
      if (list.hidden) this.open("");
    });
    field.addEventListener("input", () => this.open(field.value));
    field.addEventListener("blur", () => this.close());
    field.addEventListener("keydown", (event) => this.press(event));
    // The field keeps the focus until the click is over
    list.addEventListener("pointerdown", (event) => event.preventDefault());
    list.addEventListener("click", (event) => {
      const key = (event.target as HTMLElement).closest<HTMLElement>("[data-key]")?.dataset.key;
      if (key !== undefined) this.take(key);
    });
  }

  set(options: Option[]) {
    this.options = options;
  }

  has(key: string) {
    return this.options.some((option) => option.key === key);
  }

  /** Shows which one is open, without opening it. */
  show(key: string) {
    this.chosen = this.options.find((option) => option.key === key);
    if (this.list.hidden) this.field.value = this.chosen?.name ?? "";
  }

  private take(key: string) {
    this.close();
    this.field.blur();
    this.choose(key);
  }

  private open(typed: string) {
    this.shown = matching(this.options, typed);
    this.at = typed ? 0 : Math.max(0, this.shown.findIndex((option) => option.key === this.chosen?.key));
    let group = "";
    const rows = this.shown.flatMap((option, place) => {
      const row = document.createElement("li");
      row.role = "option";
      row.id = `map-${place}`;
      row.dataset.key = option.key;
      const about = document.createElement("small");
      about.textContent = option.about;
      row.append(option.name, about);
      // The best ones come first while one types, whatever they are
      if (typed || option.group === group) return [row];
      group = option.group;
      const head = document.createElement("li");
      head.role = "presentation";
      head.className = "group";
      head.textContent = group;
      return [head, row];
    });
    if (rows.length === 0) {
      const none = document.createElement("li");
      none.role = "presentation";
      none.className = "group";
      none.textContent = "No map has this name.";
      rows.push(none);
    }
    this.list.replaceChildren(...rows);
    this.list.hidden = false;
    this.field.setAttribute("aria-expanded", "true");
    this.mark(this.at);
  }

  private close() {
    this.list.hidden = true;
    this.field.setAttribute("aria-expanded", "false");
    this.field.removeAttribute("aria-activedescendant");
    this.field.value = this.chosen?.name ?? "";
  }

  private mark(place: number) {
    this.at = Math.min(this.shown.length - 1, Math.max(0, place));
    for (const row of this.list.querySelectorAll("[aria-selected]")) row.removeAttribute("aria-selected");
    const row = this.list.querySelector(`#map-${this.at}`);
    if (!row) return;
    row.setAttribute("aria-selected", "true");
    row.scrollIntoView({ block: "nearest" });
    this.field.setAttribute("aria-activedescendant", row.id);
  }

  private press(event: KeyboardEvent) {
    const steps: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 };
    const step = steps[event.key];
    if (step !== undefined) {
      event.preventDefault();
      if (this.list.hidden) this.open("");
      else this.mark(this.at + step);
    } else if (event.key === "Enter") {
      const option = this.shown[this.at];
      if (option && !this.list.hidden) this.take(option.key);
    } else if (event.key === "Escape") {
      event.stopPropagation();
      this.close();
      this.field.blur();
    }
  }
}
