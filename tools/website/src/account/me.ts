// Who uses this page. The server says it together with the page, so that nobody has to ask for it: src/routes/__root.tsx

export const MOST_NAME = 40;

export interface Me {
  /** `null` for a visitor. */
  user: { id: string; name: string; email: string | null; isAdmin: boolean } | null;
  /** How one can sign in here. `mail` says whether the website can send emails. */
  ways: { email: boolean; discord: boolean; mail: boolean };
}

export const NOBODY: Me = { user: null, ways: { email: false, discord: false, mail: false } };

let known = NOBODY;
export const meIs = (me: Me) => void (known = me);
/** It stays the same as long as a page is open: to sign in or out loads it anew. */
export const me = (): Me => known;
