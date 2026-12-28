// Everything that this browser keeps goes through here, so that it is there again the next time. Who is signed in has some of it on all
// devices: account/sync.ts
//
// Small things, such as teams and what was chosen, are in the local storage: they are there at once, but all of them together may only have
// a few megabytes. What the simulation has made is larger, and is on shelves in the database of the browser.

export function readKept(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null");
  } catch {
    return null;
  }
}

type Hear = (key: string) => void;
const onKeep = new Set<Hear>();
const onArrive = new Set<Hear>();
const listen = (all: Set<Hear>, hear: Hear) => {
  all.add(hear);
  return () => void all.delete(hear);
};
/** Hears the key of whatever a page keeps. The result ends it. */
export const hearKept = (hear: Hear) => listen(onKeep, hear);
/** Hears the key of whatever comes from another device, so that a page can show it. The result ends it. */
export const hearArrived = (hear: Hear) => listen(onArrive, hear);

function write(key: string, value: unknown): boolean {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

/** Whether it is kept. If not, the page still works until it is closed. */
export function keep(key: string, value: unknown): boolean {
  const isKept = write(key, value);
  if (isKept) for (const hear of onKeep) hear(key);
  return isKept;
}

/** The same for something from another device. `null` forgets it. */
export function arrive(key: string, value: unknown): boolean {
  if (value === null) localStorage.removeItem(key);
  const isKept = value === null || write(key, value);
  if (isKept) for (const hear of onArrive) hear(key);
  return isKept;
}

const DATABASE = "rust4gw";
/** What is on the shelves, without its content, so that finding the oldest one does not read all of them. */
const LABELS = "labels";
const CONTENTS = "contents";

interface Label {
  id: string;
  shelf: string;
  key: string;
  /** Things of another version cannot be read any more. */
  version: number;
  /** Milliseconds since 1970. */
  at: number;
}

const done = <T>(request: IDBRequest<T>): Promise<T> =>
  new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
const over = (work: IDBTransaction): Promise<void> =>
  new Promise((resolve, reject) => {
    work.oncomplete = () => resolve();
    work.onabort = () => reject(work.error);
  });

let opened: Promise<IDBDatabase> | null = null;
function open(): Promise<IDBDatabase> {
  return (opened ??= new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore(LABELS, { keyPath: "id" }).createIndex("shelf", "shelf");
      request.result.createObjectStore(CONTENTS);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  }));
}

/** JSON takes ten times the place. */
async function pack(value: unknown): Promise<ArrayBuffer> {
  return new Response(new Blob([JSON.stringify(value)]).stream().pipeThrough(new CompressionStream("deflate-raw"))).arrayBuffer();
}
async function unpack(content: ArrayBuffer): Promise<unknown> {
  return new Response(new Blob([content]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).json();
}

let isAsked = false;
/** Browsers throw away what a page has kept when they need the place, unless it has asked. */
async function askToStay() {
  if (isAsked) return;
  isAsked = true;
  const { storage } = navigator;
  if (storage?.persist && !(await storage.persisted())) await storage.persist();
}

/** The newest `most` things of one kind, each with a key. Nothing here fails: what cannot be read is not there. */
export class Shelf<T> {
  readonly #name: string;
  readonly #most: number;
  readonly #version: number;
  /** What is not written yet. Something newer with the same key takes its place. */
  readonly #waiting = new Map<string, T>();
  #writing: Promise<void> | null = null;

  /** `version` has to change when `T` does, so that nobody reads an old one as a new one. */
  constructor(name: string, { most, version }: { most: number; version: number }) {
    this.#name = name;
    this.#most = most;
    this.#version = version;
  }

  #idOf(key: string) {
    return `${this.#name}/${key}`;
  }

  /** The newest first. */
  async #labels(database: IDBDatabase): Promise<Label[]> {
    const all: Label[] = await done(database.transaction(LABELS).objectStore(LABELS).index("shelf").getAll(this.#name));
    return all.sort((a, b) => b.at - a.at);
  }

  async #remove(database: IDBDatabase, ids: string[]) {
    if (ids.length === 0) return;
    const work = database.transaction([LABELS, CONTENTS], "readwrite");
    for (const id of ids) {
      work.objectStore(LABELS).delete(id);
      work.objectStore(CONTENTS).delete(id);
    }
    await over(work);
  }

  async #write(database: IDBDatabase, key: string, value: T) {
    const content = await pack(value);
    const id = this.#idOf(key);
    const work = database.transaction([LABELS, CONTENTS], "readwrite");
    const label: Label = { id, shelf: this.#name, key, version: this.#version, at: Date.now() };
    work.objectStore(LABELS).put(label);
    work.objectStore(CONTENTS).put(content, id);
    await over(work);
  }

  async #writeAll() {
    void askToStay().catch(() => null);
    const database = await open();
    // Something may come in while the last one is written
    while (this.#waiting.size > 0) {
      for (const [key, value] of this.#waiting) {
        this.#waiting.delete(key);
        await this.#write(database, key, value);
      }
      const all = await this.#labels(database);
      await this.#remove(database, all.filter((it, at) => at >= this.#most || it.version !== this.#version).map((it) => it.id));
    }
    this.#writing = null;
  }

  /** Is over when it is written, which nobody has to wait for. */
  keep(key: string, value: T): Promise<void> {
    this.#waiting.set(key, value);
    this.#writing ??= this.#writeAll().catch(() => {
      this.#waiting.clear();
      this.#writing = null;
    });
    return this.#writing;
  }

  async read(key: string): Promise<T | null> {
    const waiting = this.#waiting.get(key);
    if (waiting !== undefined) return waiting;
    try {
      const work = (await open()).transaction([LABELS, CONTENTS]);
      const id = this.#idOf(key);
      const [label, content] = await Promise.all([done(work.objectStore(LABELS).get(id)), done(work.objectStore(CONTENTS).get(id))]);
      return label?.version === this.#version && content ? ((await unpack(content)) as T) : null;
    } catch {
      return null;
    }
  }

  /** The keys of all that is there, the newest first. */
  async keys(): Promise<string[]> {
    try {
      return (await this.#labels(await open())).filter((it) => it.version === this.#version).map((it) => it.key);
    } catch {
      return [];
    }
  }
}
