// The pictures on the tiles of the start page.

import { useMemo } from "preact/hooks";
import type { Outline, Start } from "../site/data";
import { readOpen } from "../site/now";
import { SkillTile } from "../site/ui";

/** The ground of a map with north at the top, and what is put on it in the X and Y of the map. */
function Ground({ ground, children }: { ground: Outline; children?: preact.ComponentChildren }) {
  const { west, south, east, north } = ground;
  return (
    <svg viewBox={`${west} ${-north} ${east - west} ${north - south}`} preserveAspectRatio="xMidYMid slice">
      <g transform="scale(1 -1)">
        <path class="ground" d={ground.path} />
        {children}
      </g>
    </svg>
  );
}

export function MapPreview({ ground, foes }: { ground: Outline; foes: [number, number][] }) {
  const size = (ground.east - ground.west) / 150;
  return (
    <Ground ground={ground}>
      {foes.map(([x, y], at) => (
        <circle key={at} class="foe" cx={x} cy={y} r={size} />
      ))}
    </Ground>
  );
}

/** Shown until there is a team of one's own. */
const EXAMPLE: [name: string, skills: string[]][] = [
  ["You", ["Signet of Spirits", "Bloodsong", "Vampirism", "Painful Bond", "Spirit Siphon", "Channeled Strike", "Summon Spirits", "Flesh of My Flesh"]],
  ["Gwen", ["Energy Surge", "Cry of Frustration", "Mistrust", "Unnatural Signet", "Shatter Hex", "Power Drain", "Power Spike", "Resurrection Chant"]],
  ["Norgu", ["Energy Surge", "Cry of Frustration", "Mistrust", "Unnatural Signet", "Shatter Hex", "Power Drain", "Power Spike", "Flesh of My Flesh"]],
  ["Xandra", ["Soul Twisting", "Shelter", "Union", "Displacement", "Armor of Unfeeling", "Power Drain", "Leech Signet", "Flesh of My Flesh"]],
  ["Zei Ri", ["Signet of Spirits", "Bloodsong", "Weapon of Shadow", "Spirit Transfer", "Mend Body and Soul", "Spirit Light", "Spirit Siphon", "Death Pact Signet"]],
];

type Skill = { name: string; profession: string | null; elite: boolean };

export function TeamPreview({ skills }: { skills: Start["skills"] }) {
  const rows = useMemo(() => {
    const all = skills.map(([id, name, profession, elite]) => ({ id, name, profession, elite: elite === 1 }));
    const none: Skill = { name: "", profession: null, elite: false };
    const own = readOpen();
    if (own) {
      const byId = new Map(all.map((it) => [it.id, it]));
      return own.members.map((it, at) => ({ name: at === 0 ? "You" : it.name, skills: it.skills.map((id) => byId.get(id) ?? none) }));
    }
    const byName = new Map(all.map((it) => [it.name, it]));
    return EXAMPLE.map(([name, wanted]) => ({ name, skills: wanted.map((it) => byName.get(it) ?? none) }));
  }, [skills]);
  return (
    <div class="bars">
      {rows.map(({ name, skills }, at) => (
        <div key={at}>
          <span>{name}</span>
          {skills.map((it, slot) => (
            <SkillTile key={slot} {...it} />
          ))}
        </div>
      ))}
    </div>
  );
}
