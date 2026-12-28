// Fields that one writes in or pulls. What is written only counts when somebody is done: with Enter, or in the next field. React's `onChange` tells
// of every letter instead, so these listen to the event of the browser.

import { useEffect, useRef, useState, type InputHTMLAttributes, type RefObject, type TextareaHTMLAttributes } from "react";
import { flushSync } from "react-dom";

interface Done {
  value: string | number;
  /** Is called when somebody is done. If it changes nothing, the field shows `value` again. */
  write: (text: string) => void;
}
type Own = "value" | "onChange" | "onInput" | "defaultValue";

function useDone<E extends HTMLInputElement | HTMLTextAreaElement>(write: (text: string) => void): RefObject<E | null> {
  const box = useRef<E>(null);
  const last = useRef(write);
  last.current = write;
  useEffect(() => {
    const own = box.current!;
    const done = () => last.current(own.value);
    // Saving and simulating with the keyboard take what is in the field right now
    const press = (event: Event) => {
      const { key, ctrlKey, metaKey } = event as KeyboardEvent;
      if ((ctrlKey || metaKey) && (key === "s" || key === "Enter")) flushSync(done);
    };
    own.addEventListener("change", done);
    own.addEventListener("keydown", press);
    return () => {
      own.removeEventListener("change", done);
      own.removeEventListener("keydown", press);
    };
  }, []);
  return box;
}

/** What is being written, as long as nobody is done. */
function useWritten({ value, write }: Done) {
  const [written, setWritten] = useState<string | null>(null);
  const done = (text: string) => {
    write(text);
    setWritten(null);
  };
  return { shown: written ?? String(value), setWritten, done };
}

export function Field({ value, write, ...others }: Done & Omit<InputHTMLAttributes<HTMLInputElement>, Own>) {
  const { shown, setWritten, done } = useWritten({ value, write });
  const box = useDone<HTMLInputElement>(done);
  return <input {...others} ref={box} value={shown} onInput={(event) => setWritten(event.currentTarget.value)} />;
}

/** The same with more than one line. */
export function LongField({ value, write, ...others }: Done & Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, Own>) {
  const { shown, setWritten, done } = useWritten({ value, write });
  const box = useDone<HTMLTextAreaElement>(done);
  return <textarea {...others} ref={box} value={shown} onInput={(event) => setWritten(event.currentTarget.value)} />;
}

/** A handle on a line. `pull` tells where it is, and `done` that it was let go. */
export function Slider({ value, pull, done, ...others }: { value: number; pull: (value: number) => void; done: () => void } & Omit<InputHTMLAttributes<HTMLInputElement>, Own>) {
  const box = useDone<HTMLInputElement>(done);
  return <input {...others} ref={box} type="range" value={value} onInput={(event) => pull(event.currentTarget.valueAsNumber)} />;
}
