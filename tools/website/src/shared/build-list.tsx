// All builds for one character that people share: /builds for the player, and /hero-builds

import { useEffect, useMemo, useState } from "react";
import { professionsOf } from "../build-editor/words";
import { Check, Classes as ClassFilter, List, ListPage, Part, type Chip, type Chosen, type Column } from "../database/frame";
import type { Start } from "../site/data";
import { linkTo } from "../site/now";
import { ClassTile, SkillTile } from "../site/ui";
import { amount, capital, count, whyOf } from "../site/words";
import { askBuilds } from "./calls";
import { dayOf, Stars } from "./list";
import { KINDS, type BuildKind, type SharedRow } from "./shared";
import { Ways } from "./ways";

interface Skill {
  name: string;
  profession: string | null;
  elite: boolean;
}
const NO_SKILL: Skill = { name: "", profession: null, elite: false };

/** The order of the server is the best one: server/shared.ts */
type Row = SharedRow & { rank: number; profession: string; of: string; skills: Skill[] };

const WORDS: Record<BuildKind, { title: string; note: string; none: string }> = {
  build: {
    title: "Builds",
    note: '"Share this build" in the build editor puts yours in here. It is in the menu beside each member of the team.',
    none: 'Nobody has shared a build yet. Be the first: "Share this build" is in the build editor, in the menu beside you.',
  },
  hero: {
    title: "Hero builds",
    note: '"Share this build" in the build editor puts one of yours in here. It is in the menu beside each hero.',
    none: 'Nobody has shared a hero build yet. Be the first: "Share this build" is in the build editor, in the menu beside each hero.',
  },
};

export function BuildList({ kind, skills, chosen }: { kind: BuildKind; skills: Start["skills"]; chosen: Chosen }) {
  const { address, set } = chosen;
  const [all, setAll] = useState<SharedRow[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void askBuilds({ data: { kind } }).then(setAll, (error: unknown) => setFailed(whyOf(error))), []);
  const rows = useMemo(() => {
    const known = new Map(skills.map(([id, name, profession, elite]): [number, Skill] => [id, { name, profession, elite: elite === 1 }]));
    return (all ?? []).map((it, rank): Row => {
      const profession = it.classes[0] ?? "";
      return { ...it, rank, profession, of: professionsOf({ profession, secondary: it.bar?.secondary }), skills: (it.bar?.skills ?? []).map((id) => known.get(id) ?? NO_SKILL) };
    });
  }, [all]);

  const profession = address.get("class");
  const isMine = address.has("mine");
  /** Whom it is for, if somebody comes from the build editor: build-editor/party.tsx */
  const on = address.get("on");
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const found = rows.filter((it) => {
    const about = [it.name, it.by, it.of, ...it.skills.map((skill) => skill.name)].join(" ").toLowerCase();
    return (!profession || it.profession === profession) && (!isMine || it.isMine) && words.every((word) => about.includes(word));
  });
  const chips: Chip[] = [...(profession ? [{ name: capital(profession), clear: { class: null } }] : []), ...(isMine ? [{ name: "Mine", clear: { mine: null } }] : [])];

  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Name",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <span className="named">
          <ClassTile of={it.profession} />
          <span>
            <b>{it.name}</b> <span className="quiet">by {it.by}</span>
          </span>
        </span>
      ),
    },
    { key: "class", name: "Professions", order: (a, b) => a.of.localeCompare(b.of), cell: (it) => it.of },
    {
      key: "skills",
      name: "Skills",
      cell: (it) => (
        <span className="skills">
          {it.skills.map((skill, at) => (
            <SkillTile key={at} {...skill} title={skill.name} />
          ))}
        </span>
      ),
    },
    { key: "rank", name: "Rating", order: (a, b) => a.rank - b.rank, cell: (it) => <Stars {...it} /> },
    { key: "copies", name: "Copies", isNumber: true, order: (a, b) => b.copies - a.copies, cell: (it) => amount(it.copies) },
    { key: "changed", name: "Changed", isNumber: true, order: (a, b) => b.changedAt - a.changedAt, cell: (it) => dayOf(it.changedAt) },
  ];
  const { page } = KINDS[kind];
  const { title, note, none } = WORDS[kind];
  return (
    <ListPage
      title={title}
      ways={<Ways at={page} />}
      hint="Name, skill or player"
      chosen={chosen}
      chips={chips}
      counted={all ? (found.length === rows.length ? count(rows.length, "build") : `${amount(found.length)} of ${count(rows.length, "build")}`) : ""}
      show={`Show ${count(found.length, "build")}`}
      note={note}
      filters={
        <>
          <Part name="Profession">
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
        details={(it) => linkTo(page, it.id, { on })}
        short={(it) => ({ picture: <ClassTile of={it.profession} />, name: it.name, about: `${it.of}, by ${it.by}`, ...(it.stars === null ? {} : { number: it.stars.toFixed(1) }) })}
        foot="The best ones are first. One vote alone does not count much."
        loading={all === null && !failed ? "Loading the builds" : null}
        empty={failed ? `They could not be loaded. ${failed}` : rows.length === 0 ? none : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
