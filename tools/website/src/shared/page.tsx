import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../community/picture.css";
import "../community/style.css";
import "./style.css";
import { useChosen, useFiles, type Chosen } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { BuildPage } from "./build";
import { BuildList } from "./build-list";
import { HeroTeamList, HeroTeamPage } from "./hero-teams";
import { SharedList } from "./list";
import { SharedPage } from "./one";
import { isBuild, KINDS, type BuildKind, type SharedOne } from "./shared";

interface Of {
  /** `undefined` for the list, and `null` if there is none with this address. */
  one: SharedOne | null | undefined;
  /** What the list has. */
  kind: "team" | "heroes" | BuildKind;
}

export function Shared({ one, kind }: Of) {
  const { page, one: name } = KINDS[kind];
  const chosen = useChosen(one === undefined ? page : undefined);
  return (
    <>
      <Bar at={one ? KINDS[one.kind].page : page} choose={chosen.choose} />
      {one === null ? (
        <p className="starting">
          This is not there any more. <a href={linkTo(page, null)}>{`See every ${name} that is shared`}</a>
        </p>
      ) : one?.kind === "heroes" ? (
        <HeroTeamPage one={one} />
      ) : one && isBuild(one.kind) ? (
        <BuildPage one={one} kind={one.kind} />
      ) : kind === "heroes" && !one ? (
        <HeroTeamList chosen={chosen} />
      ) : isBuild(kind) && !one ? (
        <Builds kind={kind} chosen={chosen} />
      ) : (
        <Teams one={one} chosen={chosen} />
      )}
    </>
  );
}

function Teams({ one, chosen }: { one: SharedOne | undefined; chosen: Chosen }) {
  const { files, failed } = useFiles("maps");
  if (!files) return <LoadingScreen of={openedTool("teams")} failed={failed} />;
  return one ? <SharedPage one={one} maps={files.maps.maps} /> : <SharedList maps={files.maps.maps} chosen={chosen} />;
}

function Builds({ kind, chosen }: { kind: BuildKind; chosen: Chosen }) {
  const { files, failed } = useFiles("start");
  return files ? <BuildList kind={kind} skills={files.start.skills} chosen={chosen} /> : <LoadingScreen of={openedTool(KINDS[kind].page)} failed={failed} />;
}
