// What somebody has written beside what they share. Pages of the two wikis become links, and nothing else does: everybody can write here.

const PAGE = /(https:\/\/(?:gwpvx\.fandom\.com|wiki\.guildwars\.com)\/wiki\/[^\s"<>]*[^\s"<>.,;:!?])/;

/** The text in pieces, with what is a link at every second place. */
export const piecesOf = (text: string): string[] => text.split(PAGE);

export const Notes = ({ text, isQuiet = false }: { text: string; isQuiet?: boolean }) => (
  <p className={isQuiet ? "note-text quiet" : "note-text"}>
    {piecesOf(text).map((it, at) =>
      at % 2 === 0 ? (
        it
      ) : (
        <a key={at} href={it} target="_blank" rel="noreferrer">
          {decodeURI(it).replace(/^https:\/\/[^/]+\/wiki\//, "").replaceAll("_", " ")}
        </a>
      ),
    )}
  </p>
);
