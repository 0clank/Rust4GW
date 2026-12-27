// Reading the words of a wiki page.

export const letters = (text: string) => text.toLowerCase().replace(/[^a-z]/g, "");

/** The one of this name, or the only one whose name begins like that. */
export function closest<T>(word: string, all: T[], nameOf: (it: T) => string): T | null {
  const wanted = letters(word);
  if (!wanted) return null;
  const same = all.find((it) => letters(nameOf(it)) === wanted);
  if (same) return same;
  const begin = all.filter((it) => letters(nameOf(it)).startsWith(wanted));
  return new Set(begin.map(nameOf)).size === 1 ? begin[0]! : null;
}

/** Without links, templates and tags. Skills stay by their names, and nothing stays of links to other builds. */
export function withoutMarkup(text: string): string {
  return text
    .replace(/\[\[Build:[^\]]*\]\]/g, "")
    .replace(/\{\{skill (?:pvx)?icon\|([^|}]+)[^}]*\}\}/gi, "$1")
    .replace(/\{\{inlinepvx\|([^@}]+)[^}]*\}\}/gi, "$1")
    .replace(/\[\[(?:[^\]|]*\|)?([^\]@]*)(?:@\d+)?\]\]?/g, "$1")
    .replace(/<[^>]*>/g, "")
    .replace(/'''?/g, "")
    .replaceAll("&nbsp;", " ");
}
