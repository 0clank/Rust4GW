import type { Foe, Group } from "./world";

export interface FoeKind {
  name: string;
  /** Such as `26` or `24 to 26` */
  levels: string;
  isBoss: boolean;
  foes: Foe[];
}

/** The foes of each kind: those that stand there most often first, and bosses at the end. */
export function foeKinds(groups: readonly Pick<Group, "foes">[]): FoeKind[] {
  const kinds = Map.groupBy(groups.flatMap(({ foes }) => foes), ({ boss, name }) => `${boss} ${name}`);
  return [...kinds.values()]
    .map((foes) => {
      const levels = foes.map(({ level }) => level);
      const [least, most] = [Math.min(...levels), Math.max(...levels)];
      return { name: foes[0]!.name, levels: least === most ? String(least) : `${least} to ${most}`, isBoss: foes[0]!.boss, foes };
    })
    .sort((a, b) => Number(a.isBoss) - Number(b.isBoss) || b.foes.length - a.foes.length || a.name.localeCompare(b.name));
}
