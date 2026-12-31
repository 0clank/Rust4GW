// What a visitor sees on the account page.

import { useState, type FormEvent, type ReactNode } from "react";
import { Sign } from "../site/ui";
import { askForPassword, goToDiscord, setPassword, signIn, signUp } from "./auth";
import { me, MOST_NAME } from "./me";

/** Does what a button says, and shows what went wrong. */
export function useDoing(): { isBusy: boolean; wrong: string; act: (doing: () => Promise<unknown>) => Promise<void> } {
  const [isBusy, setBusy] = useState(false);
  const [wrong, setWrong] = useState("");
  const act = async (doing: () => Promise<unknown>) => {
    setBusy(true);
    setWrong("");
    try {
      await doing();
    } catch (error) {
      setWrong(error instanceof Error ? error.message : String(error));
    }
    setBusy(false);
  };
  return { isBusy, wrong, act };
}

interface FieldOf {
  name: string;
  label: string;
  kind: "email" | "password" | "text";
  /** What the browser fills in: https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/autocomplete */
  fill: string;
}
const EMAIL: FieldOf = { name: "email", label: "Email", kind: "email", fill: "username" };
const PASSWORD: FieldOf = { name: "password", label: "Password", kind: "password", fill: "current-password" };
export const NEW_PASSWORD: FieldOf = { name: "new", label: "New password, at least 8 characters", kind: "password", fill: "new-password" };

/** Some fields with one button. */
export function Form({ fields, button, send, children }: { fields: FieldOf[]; button: string; send: (values: Record<string, string>) => Promise<unknown>; children?: ReactNode }) {
  const { isBusy, wrong, act } = useDoing();
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const values = Object.fromEntries([...new FormData(event.currentTarget)].map(([name, value]) => [name, String(value)]));
    void act(() => send(values));
  };
  return (
    <form className="account-form" onSubmit={submit}>
      {fields.map(({ name, label, kind, fill }) => (
        <label key={name} className="choose">
          <span>{label}</span>
          <input name={name} type={kind} autoComplete={fill} required {...(kind === "text" ? { maxLength: MOST_NAME } : {})} {...(fill === "new-password" ? { minLength: 8 } : {})} />
        </label>
      ))}
      {wrong && (
        <p className="wrong" role="alert">
          {wrong}
        </p>
      )}
      <button type="submit" className="act" disabled={isBusy}>
        {button}
      </button>
      {children}
    </form>
  );
}

const reload = () => location.assign("/account");

type Shown = "in" | "up" | "forgotten";

export function SignIn() {
  const { ways } = me();
  const [shown, show] = useState<Shown>("in");
  const [said, setSaid] = useState("");
  const discord = useDoing();
  const address = new URLSearchParams(location.search);
  const token = address.get("reset");
  const other = (to: Shown, text: string) => (
    <button type="button" className="plain" onClick={() => (show(to), setSaid(""))}>
      {text}
    </button>
  );
  if (!ways.email) return <p className="empty">Nobody can sign in here at the moment. All tools work without an account.</p>;
  if (said) return <p className="empty">{said}</p>;
  if (token) {
    return (
      <Form
        fields={[NEW_PASSWORD]}
        button="Set the password"
        send={async (it) => {
          await setPassword(token, it.new!);
          history.replaceState(null, "", "/account");
          setSaid("Your new password is set. Load this page again to sign in with it.");
        }}
      />
    );
  }
  return (
    <>
      {address.has("error") && <p className="wrong account-note">{address.get("error") === "banned" ? "This account is blocked." : "Signing in did not work. Try it once more."}</p>}
      {ways.discord && (
        <div className="account-form">
          <button type="button" className="discord" disabled={discord.isBusy} onClick={() => void discord.act(() => goToDiscord(false))}>
            Continue with Discord
          </button>
          {discord.wrong && <p className="wrong">{discord.wrong}</p>}
          <p className="or">or with an email</p>
        </div>
      )}
      {shown === "in" && (
        <Form key="in" fields={[EMAIL, PASSWORD]} button="Sign in" send={async (it) => (await signIn(it.email!, it.password!), reload())}>
          <p className="account-others">
            {other("up", "Create an account")}
            {other("forgotten", "Forgot the password?")}
          </p>
        </Form>
      )}
      {shown === "up" && (
        <Form
          key="up"
          fields={[{ name: "name", label: "Name, which others see on what you share", kind: "text", fill: "nickname" }, EMAIL, NEW_PASSWORD]}
          button="Create the account"
          send={async (it) => {
            if (await signUp(it.name!, it.email!, it.new!)) reload();
            else setSaid(`Open the link that was sent to ${it.email}. Then your account is ready.`);
          }}
        >
          <p className="account-others">
            {other("in", "I have an account")}
            <a href="/privacy">What is stored</a>
          </p>
        </Form>
      )}
      {shown === "forgotten" &&
        (ways.mail ? (
          <Form
            key="forgotten"
            fields={[EMAIL]}
            button="Send me a link"
            send={async (it) => {
              await askForPassword(it.email!);
              setSaid(`If there is an account for ${it.email}, a link to set a new password is on its way.`);
            }}
          >
            <p className="account-others">{other("in", "Back")}</p>
          </Form>
        ) : (
          <div className="account-form">
            <p>This website cannot send emails. Ask an admin for a link with which you can set a new password.</p>
            <p className="account-others">{other("in", "Back")}</p>
          </div>
        ))}
    </>
  );
}

const GOOD_FOR: [sign: "team" | "user" | "link", title: string, text: string][] = [
  ["team", "Your teams everywhere", "Teams and ways that you save are on your phone and on your PC, and no browser can lose them."],
  ["user", "Say once what you have", "Your heroes, classes and elites go along, so the team finder only shows teams that you can play."],
  ["link", "Share what works", "Publish teams and farm routes, say which ones worked for you in the game, and take a copy."],
];

export const GoodFor = () => (
  <ul className="links">
    {GOOD_FOR.map(([sign, title, text]) => (
      <li key={title}>
        <div>
          <Sign of={sign} size={20} />
          <span>
            <b>{title}</b>
            <small>{text}</small>
          </span>
        </div>
      </li>
    ))}
  </ul>
);
