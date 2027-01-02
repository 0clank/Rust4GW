// Teams of heroes that people share, without a build for the player: /hero-teams, and /hero-teams/k3x9… for one of them

import { useEffect, useMemo, useState } from "react";
import { useDoing } from "../account/sign-in";
import type { Game } from "../build-editor/numbers";
import { newTeam } from "../build-editor/team";
import { Check, Classes as ClassFilter, List, ListPage, Part, type Chip, type Chosen, type Column } from "../database/frame";
import { Classes } from "../measured/maps";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { amount, capital, count, whyOf } from "../site/words";
import { OpenButton } from "../team-finder/open";
import { askListed } from "./calls";
import { readHeroes, withHeroes } from "./heroes";
import { dayOf, Stars } from "./list";
import { Members } from "./members";
import { Notes } from "./notes";
import { Judge, readGame } from "./one";
import type { SharedOne, SharedRow } from "./shared";
import { Ways } from "./ways";

/** The order of the server is the best one: server/shared.ts */
type Row = SharedRow & { rank: number };

export function HeroTeamList({ chosen }: { chosen: Chosen }) {
  const { address, set } = chosen;
  const [all, setAll] = useState<SharedRow[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void askListed({ data: { kind: "heroes" } }).then(setAll, (error: unknown) => setFailed(whyOf(error))), []);
  const rows = useMemo(() => (all ?? []).map((it, rank): Row => ({ ...it, rank })), [all]);

  const profession = address.get("class");
  const isMine = address.has("mine");
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const found = rows.filter((it) => {
    const about = `${it.name} ${it.by} ${it.classes.join(" ")}`.toLowerCase();
    return (!profession || it.classes.includes(profession)) && (!isMine || it.isMine) && words.every((word) => about.includes(word));
  });
  const chips: Chip[] = [...(profession ? [{ name: `With a ${profession}`, clear: { class: null } }] : []), ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : [])];
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <span className="named">
          <Sign of="shield" size={17} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by}</span>
          </span>
        </span>
      ),
    },
    { key: "heroes", name: "Heroes", isNumber: true, order: (a, b) => b.classes.length - a.classes.length, cell: (it) => it.classes.length },
    { key: "classes", name: "Classes", cell: (it) => <Classes of={it.classes} /> },
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => <Stars {...it} /> },
    { key: "copies", name: "Copies", isNumber: true, order: (a, b) => b.copies - a.copies, cell: (it) => amount(it.copies) },
    { key: "changed", name: "Changed", isNumber: true, order: (a, b) => b.changedAt - a.changedAt, cell: (it) => dayOf(it.changedAt) },
  ];
  return (
    <ListPage
      title="Hero teams"
      ways={<Ways at="hero-teams" />}
      hint="Name, class or player"
      chosen={chosen}
      chips={chips}
      counted={all ? (found.length === rows.length ? count(rows.length, "hero team") : `${amount(found.length)} of ${count(rows.length, "hero team")}`) : ""}
      show={`Show ${count(found.length, "hero team")}`}
      note={'Heroes to take along, whatever you play yourself. The build editor puts yours in here, with "Share only the heroes".'}
      filters={
        <>
          <Part name="With a hero who is a">
            <ClassFilter value={profession} choose={(value) => set({ class: value })} />
          </Part>
          <Part name="Only">
            <Check name="What I have shared" is={isMine} set={(is) => set({ mine: is ? "1" : null })} />
          </Part>
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="rank"
        chosen={chosen}
        keyOf={(it) => it.id}
        map={() => null}
        details={(it) => linkTo("hero-teams", it.id)}
        short={(it) => ({ picture: <Sign of="shield" size={20} />, name: it.name, about: `${count(it.classes.length, "hero", "heroes")}, by ${it.by}`, ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }) })}
        foot="The best ones are first. One vote alone does not count much."
        loading={all === null && !failed ? "Loading the hero teams" : null}
        empty={failed ? `They could not be loaded. ${failed}` : rows.length === 0 ? 'Nobody has shared a hero team yet. Be the first: "Share" is in the build editor.' : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}

export function HeroTeamPage({ one: first }: { one: SharedOne }) {
  const [one, setOne] = useState(first);
  const [game, setGame] = useState<Game | null>(null);
  const { wrong, act } = useDoing();
  useEffect(() => {
    document.title = `${one.name} - Rust4GW`;
    void act(async () => setGame(await readGame()));
  }, []);
  const team = game && readHeroes(game.basics, one.content);
  return (
    <main className="shared-one">
      <section className="pane">
        <div className="head">
          <h1>{one.name}</h1>
          <span className="last">
            <Stars {...one} />
          </span>
        </div>
        <p className="about">
          {capital(count(one.classes.length, "hero", "heroes"))} by <b>{one.by}</b>, for any build of your own. {capital(dayOf(one.changedAt))}, copied {count(one.copies, "time")}.
        </p>
        {one.isHidden && <p className="wrong about">An admin has hidden this. Only you and admins can see it.</p>}
        {one.note && <Notes text={one.note} />}
        {team && team.notes !== "" && team.notes !== one.note && <Notes text={team.notes} isQuiet />}
        {game && team && <Members game={game} members={team.heroes} />}
      </section>
      <aside className="pane">
        {wrong && <p className="wrong about">{wrong}</p>}
        <div className="card-buttons">
          <a className="button is-main" href={linkTo("build-editor", null, { heroes: one.id })}>
            Take them in the build editor
          </a>
          {game && team && <OpenButton game={game} team={withHeroes(newTeam(game.basics), team)} to="shopping-list" isMain={false} text="What you still need for them" />}
        </div>
        <p className="about quiet">They take the place of the heroes in the team that is open in the build editor. Your own build stays. Undo brings the others back.</p>
        <Judge one={one} set={setOne} />
      </aside>
    </main>
  );
}
