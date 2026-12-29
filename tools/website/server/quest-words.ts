// The words of the wiki about quests as a page should show them.

/** Without its marks for mistakes of the game, its footnotes and what is left of its brackets. */
export const said = (words: unknown): string =>
  String(words)
    .replace(/ ?\[ ?(?:sic|\d+(?= )) ?\]/g, "")
    .replace(/\[ (?=\S)/g, "[")
    .replace(/ (?:\] ?)?(?=[.,](?: |$))/g, "")
    .replace(/(joins your party)\.? \d+$/, "$1")
    .trim();

/** What the quest log says. The wiki puts what changes there in brackets: "You have [3..0] group[s] left", "[0..6]/6 slain". */
export const stepSaid = (words: unknown): string =>
  said(words)
    .replace(/ ?\[s\]/g, "s")
    .replace(/\[(\d+)[^\d\]]+\d+\](?=\/\d)/g, "$1")
    .replace(/\[(\d+)(?:\.{2,3}|…|-)(\d+)\]/g, "$1 to $2")
    .replace(/\[(\d+)\]/g, "$1")
    .replace(/\[(?=\d[^\]]*$)|\]\](?![^[]*\[)/g, "");
