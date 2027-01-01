// The finals: who plays against whom, and how it ended. Each game can be watched in the cinema.

import { useEffect, useState } from "react";
import { readTeam, type Team } from "../build-editor/team";
import type { Game } from "../build-editor/numbers";
import { linkToFilm } from "../cinema/link";
import { Classes } from "../measured/maps";
import { Sign } from "../site/ui";
import { capital, whyOf } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import { askFinalist } from "./calls";
import { contestOf, firstPairs, linkToRace, scoreOf, type Duel, type Finalist, type Tournament } from "./tournament";
import { FINALISTS, NAME_OF, ROUNDS, timesOf, type Round } from "./week";
import { momentOf, nameOf } from "./words";

interface Shown {
  game: Game;
  shown: Tournament;
  now: number;
  /** Whether the page may say how the final ended. */
  isTold: boolean;
  tell: () => void;
}

export function Finals({ game, shown, now, isTold, tell }: Shown) {
  const { week, duels, teams, isPlayable } = shown;
  const [opened, open] = useState<Finalist | null>(null);
  const first = duels[0]?.round ?? firstPairs(Math.min(teams.length, FINALISTS))?.round;
  if (!first) return null;
  const rounds = ROUNDS.filter((it) => it <= first);
  return (
    <section className="pane finals" aria-label="Finals">
      <div className="head">
        <h2>Finals</h2>
        <small>Whoever wins two games goes on. Each game has a new chance, the same for both teams.</small>
      </div>
      <div className="bracket" data-rounds={rounds.length}>
        {rounds.map((round) => (
          <Column key={round} round={round} duels={duels.filter((it) => it.round === round)} week={week} now={now} isPlayable={isPlayable} isTold={round !== 2 || isTold} tell={tell} opened={opened} open={open} />
        ))}
      </div>
      {opened && <OpenedTeam key={opened.id} game={game} shown={shown} of={opened} close={() => open(null)} />}
    </section>
  );
}

interface ColumnOf extends Pick<Shown, "now" | "isTold" | "tell"> {
  round: Round;
  duels: readonly Duel[];
  week: string;
  isPlayable: boolean;
  opened: Finalist | null;
  open: (it: Finalist | null) => void;
}
function Column({ round, duels, week, now, ...more }: ColumnOf) {
  const shown = timesOf(week).shown[round];
  const isLate = duels.some((it) => it.isLate);
  return (
    <div className="round">
      <h3>
        {NAME_OF[round]}
        <small className={isLate ? "fair" : undefined}>{isLate ? "The server still plays" : now < shown ? momentOf(shown) : ""}</small>
      </h3>
      <div>
        {duels.length > 0 ? duels.map((it) => <Pair key={it.number} of={it} week={week} {...more} />) : Array.from({ length: round / 2 }, (_, at) => <div key={at} className="duel is-empty" />)}
      </div>
    </div>
  );
}

function Pair({ of, week, isPlayable, isTold, tell, opened, open }: { of: Duel } & Omit<ColumnOf, "round" | "duels" | "now">) {
  const { round, number, one, other, games, winner } = of;
  const score = scoreOf(games);
  const isOver = winner !== null && isTold;
  const isPass = one === null || other === null;
  const line = (it: Finalist | null, at: 1 | 2) => (
    <div className={isOver && !isPass ? (winner === at ? "side is-winner" : "side is-loser") : "side"}>
      {it ? (
        <button type="button" className="bare" aria-expanded={opened?.id === it.id} title="See this team" onClick={() => open(opened?.id === it.id ? null : it)}>
          <small className="number">{it.rank}</small>
          <b>{nameOf(it)}</b>
          <Classes of={it.classes} />
        </button>
      ) : (
        <span className="quiet">{isPass && winner !== null ? "Free pass" : "Nobody"}</span>
      )}
      {isOver && !isPass && <b className="number">{score[at - 1]}</b>}
    </div>
  );
  const linkTo = (game: number) => linkToRace({ week, round, duel: number, game });
  return (
    <div className="duel">
      {line(one, 1)}
      {line(other, 2)}
      {winner !== null && !isPass && (
        <div className="games">
          {isTold ? (
            isPlayable && (
              <>
                <span className="quiet">Watch game</span>
                {games.map((_, at) => (
                  <a key={at} className="button" href={linkTo(at)} aria-label={`Watch game ${at + 1}`}>
                    {at + 1}
                  </a>
                ))}
              </>
            )
          ) : (
            <>
              {isPlayable && (
                <a className="button is-main" href={linkTo(0)}>
                  <Sign of="play" size={13} />
                  Watch the final
                </a>
              )}
              <button type="button" className="ghost" onClick={tell}>
                Show the result
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** What a team of the finals is made of. */
function OpenedTeam({ game, shown, of, close }: { game: Game; shown: Tournament; of: Finalist; close: () => void }) {
  const [team, setTeam] = useState<Team | null>(null);
  const [film, setFilm] = useState<string>();
  const [failed, setFailed] = useState("");
  useEffect(() => {
    const read = async () => {
      const found = readTeam(game.basics, JSON.parse(await askFinalist({ data: { week: shown.week, id: of.id } })));
      if (!found) throw new Error("This team is not there any more.");
      const own = { ...found, name: nameOf(of) };
      setTeam(own);
      if (shown.isPlayable) setFilm(await linkToFilm(game, own, shown.seeds[0]!, undefined, contestOf(shown).id));
    };
    read().catch((error: unknown) => setFailed(whyOf(error)));
  }, []);
  return (
    <div className="opened-team">
      <div className="about-opened">
        <h3>{nameOf(of)}</h3>
        <span className="quiet">{`by ${of.by}, place ${of.rank} before the finals`}</span>
        <button type="button" className="ghost icon-only last" aria-label="Close" onClick={close}>
          <Sign of="close" size={13} />
        </button>
      </div>
      <ul className="shared-members">
        {(team?.members ?? []).map((it, at) => (
          <li key={at}>
            <span>
              <b>{it.name}</b>
              <small>{[it.profession, it.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
            </span>
            <SkillBar game={game} member={it} />
          </li>
        ))}
      </ul>
      {failed && <p className="wrong">{failed}</p>}
      {team && (
        <div className="row">
          <OpenButton game={game} team={team} text="Open in the build editor" />
          {film && (
            <a className="button" href={film}>
              <Sign of="play" size={13} />
              Watch it alone
            </a>
          )}
        </div>
      )}
    </div>
  );
}

