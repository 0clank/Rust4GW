// Who is in a team: what each of them plays, and on demand what they wear.

import { useState } from "react";
import type { Game } from "../build-editor/numbers";
import type { Member } from "../build-editor/team";
import { Sign } from "../site/ui";
import { capital } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { Worn } from "./worn";

export const Members = ({ game, members }: { game: Game; members: readonly Member[] }) => (
  <ul className="shared-members">
    {members.map((it, at) => (
      <One key={at} game={game} member={it} />
    ))}
  </ul>
);

function One({ game, member }: { game: Game; member: Member }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <li>
      <span>
        <b>{member.name}</b>
        <small>{[member.profession, member.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
      </span>
      <SkillBar game={game} member={member} />
      <button type="button" className="ghost" aria-expanded={isOpen} aria-label={`Details of ${member.name}`} title="Attributes, armor, runes and weapons" onClick={() => setOpen(!isOpen)}>
        Details
        <Sign of={isOpen ? "down" : "right"} size={14} />
      </button>
      {isOpen && <Worn game={game} member={member} />}
    </li>
  );
}
