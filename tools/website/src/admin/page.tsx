import "../site/look.css";
import "../site/lists.css";
import "../account/style.css";
import "./style.css";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { me } from "../account/me";
import { Form } from "../account/sign-in";
import { Bar } from "../site/bar";
import { becomeAdmin } from "./calls";
import { OverviewPart } from "./overview";
import { RecordingsPart } from "./recordings";
import { ReportsPart } from "./reports";
import { UsersPart } from "./users";

const PARTS: Record<string, { name: string; show: () => ReactNode }> = {
  overview: { name: "Overview", show: () => <OverviewPart /> },
  users: { name: "People", show: () => <UsersPart /> },
  reports: { name: "Reports", show: () => <ReportsPart /> },
  recordings: { name: "Recordings", show: () => <RecordingsPart /> },
};

export function AdminPage({ part = "overview" }: { part: string | undefined }) {
  const { user } = me();
  if (!user?.isAdmin) return <NoAdmin isUser={user !== null} />;
  return (
    <>
      <Bar />
      <main className="admin">
        <nav aria-label="Dashboard">
          <h1>Admin dashboard</h1>
          {Object.entries(PARTS).map(([key, { name }]) => (
            <a key={key} href={key === "overview" ? "/admin" : `/admin/${key}`} aria-current={key === part ? "page" : undefined}>
              {name}
            </a>
          ))}
          <a href="/cinema">Fight cinema</a>
        </nav>
        {PARTS[part]?.show() ?? <p className="empty">There is no such page.</p>}
      </main>
    </>
  );
}

/** Whoever runs the server starts here, and all others find out that there is nothing for them. */
const NoAdmin = ({ isUser }: { isUser: boolean }) => (
  <>
    <Bar />
    <main className="account">
      <section className="pane">
        <div className="head">
          <h1>Only for admins</h1>
        </div>
        {isUser ? (
          <Form
            fields={[{ name: "code", label: "Code of this server", kind: "password", fill: "off" }]}
            button="Become an admin"
            send={async ({ code }) => {
              await becomeAdmin({ data: { code: code! } });
              location.assign("/admin");
            }}
          >
            <p className="quiet admin-hint">If you run this server, Coolify shows you the code under SERVICE_PASSWORD_ADMIN.</p>
          </Form>
        ) : (
          <div className="card-buttons">
            <a className="button is-main" href="/account">
              Sign in
            </a>
          </div>
        )}
      </section>
    </main>
  </>
);

/** What the server says, and a way to ask it once more. */
export function useAnswer<T>(ask: () => Promise<T>, on: readonly unknown[] = []): { answer: T | null; failed: string; again: () => Promise<void> } {
  const [state, setState] = useState<{ answer: T | null; failed: string }>({ answer: null, failed: "" });
  const again = useCallback(
    () =>
      ask().then(
        (answer) => setState({ answer, failed: "" }),
        (error: unknown) => setState((it) => ({ ...it, failed: error instanceof Error ? error.message : String(error) })),
      ),
    on,
  );
  useEffect(() => void again(), [again]);
  return { ...state, again };
}
