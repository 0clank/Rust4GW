// The documentation of the public API: /api. It is drawn from what the API says about itself, so it cannot be wrong about it.

import "../site/look.css";
import "../site/lists.css";
import "../about/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { useDoing } from "../account/sign-in";
import { Bar } from "../site/bar";
import { fieldsOf, typeOf, type Schema } from "./schema";

const API = "/api/v1";

interface Parameter {
  name: string;
  in: "path" | "query";
  description?: string;
  schema: Schema;
}
interface Endpoint {
  tags: [string];
  summary: string;
  parameters: Parameter[];
  responses: Record<string, { content?: Record<string, { schema?: Schema }> }>;
  /** Without one it is a file. */
  "x-example"?: string;
}
interface OpenApi {
  info: { description: string };
  tags: { name: string; description: string }[];
  paths: Record<string, { get: Endpoint }>;
}

/** `bot` is the link that adds our bot to Discord, if there is one. */
export function ApiPage({ bot }: { bot: string | null }) {
  const [api, setApi] = useState<OpenApi | null>(null);
  const { wrong, act } = useDoing();
  useEffect(
    () =>
      void act(async () => {
        const answer = await fetch(`${API}/openapi.json`);
        if (!answer.ok) throw new Error("The documentation could not be loaded.");
        setApi((await answer.json()) as OpenApi);
      }),
    [],
  );
  const home = `${location.origin}${API}`;
  return (
    <>
      <Bar />
      <main className="text-page api-page">
        <h1>Public API</h1>
        {wrong && <p className="wrong">{wrong}</p>}
        {api && (
          <>
            <p>{api.info.description}</p>
            <pre>
              <code>curl "{home}/foes?drops=plague-idol"</code>
            </pre>
            <ul>
              <li>
                All answers are JSON. A list comes in parts of 100, and <code>next</code> has the address of the next one. If something goes wrong, <code>error</code> says what.
              </li>
              <li>One address can ask 600 times in 10 minutes. After that the answer is 429 for a while.</li>
              <li>
                A slug is the name in small letters, such as <code>wajjun-bazaar</code>. Instead of that of a map or a skill, its number in the game works too.
              </li>
              <li>
                Programs can read all of this as <a href={`${API}/openapi.json`}>OpenAPI</a>.
              </li>
            </ul>
            {bot && (
              <section id="discord">
                <h2>In Discord</h2>
                <p>
                  Our app answers <code>/foe</code> with what a foe can do and drops, <code>/team</code> with the best team for a map, and <code>/best</code> with the best teams overall, with codes to paste into the game. It works in your server, and in your own messages if you add it to your account.
                </p>
                <a className="button" href={bot}>
                  Add the app to Discord
                </a>
              </section>
            )}
            {api.tags.map(({ name, description }) => (
              <section key={name}>
                <h2>{name}</h2>
                <p>{description}</p>
                {Object.entries(api.paths)
                  .filter(([, it]) => it.get.tags[0] === name)
                  .map(([path, it]) => (
                    <One key={path} path={path} of={it.get} />
                  ))}
              </section>
            ))}
          </>
        )}
      </main>
    </>
  );
}

function One({ path, of }: { path: string; of: Endpoint }) {
  const [isOpen, setOpen] = useState(false);
  const schema = of.responses["200"]?.content?.["application/json"]?.schema;
  return (
    <details className="pane" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        <code>{path}</code>
        <span>{of.summary}</span>
      </summary>
      {isOpen && (
        <div className="about">
          {of.parameters.length > 0 && (
            <>
              <h3>What you can ask</h3>
              <table>
                <tbody>
                  {of.parameters.map((it) => (
                    <tr key={it.name}>
                      <th scope="row">
                        <code>{it.in === "path" ? `{${it.name}}` : it.name}</code>
                      </th>
                      <td className="quiet">{typeOf(it.schema)}</td>
                      <td>{words(it.description)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
          {of["x-example"] ? (
            <Try example={of["x-example"]} />
          ) : (
            <a className="button" href={`${API}${path}`}>
              Download it
            </a>
          )}
          {schema && (
            <>
              <h3>What you get</h3>
              <table>
                <tbody>
                  {fieldsOf(schema).map(({ name, depth, type, about }, at) => (
                    <tr key={at}>
                      <th scope="row" style={{ paddingLeft: 10 + depth * 16 }}>
                        <code>{name}</code>
                      </th>
                      <td className="quiet">{type}</td>
                      <td>{words(about)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
        </div>
      )}
    </details>
  );
}

/** What stands between ` is something to write exactly like that. */
const words = (text = "") => text.split("`").map((it, at) => (at % 2 ? <code key={at}>{it}</code> : it));

/** So many letters of an answer are shown. */
const SHOWN = 6_000;

function Try({ example }: { example: string }) {
  const [address, setAddress] = useState(example);
  const [answer, setAnswer] = useState<{ status: number; text: string } | null>(null);
  const { isBusy, wrong, act } = useDoing();
  return (
    <>
      <h3>Try it</h3>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void act(async () => {
            const got = await fetch(API + address);
            setAnswer({ status: got.status, text: JSON.stringify(await got.json(), null, 2) });
          });
        }}
      >
        <label>
          <span>{API}</span>
          <input aria-label="Address" value={address} spellCheck={false} autoCapitalize="off" onChange={(event) => setAddress(event.currentTarget.value)} />
        </label>
        <button type="submit" className="act" disabled={isBusy}>
          Ask
        </button>
        <a className="button" href={API + address} target="_blank" rel="noreferrer">
          Open
        </a>
      </form>
      {wrong && <p className="wrong">{wrong}</p>}
      {answer && (
        <pre className={answer.status === 200 ? undefined : "is-wrong"}>
          <code>
            {answer.text.slice(0, SHOWN)}
            {answer.text.length > SHOWN && "\n…"}
          </code>
        </pre>
      )}
    </>
  );
}
