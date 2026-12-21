import { createContext, useContext, useEffect, useRef, useState } from "react";

/**
 * How long after the last keystroke a typed answer is sent, in
 * milliseconds; without it (the lesson room) only on blur or Enter. The
 * test runner sets it, so an answer is saved while the student types.
 */
export const TypingDelay = createContext<number | undefined>(undefined);

/**
 * The text a user is typing into a field whose answer lives outside it:
 * `commit` sends the text when it changed (on blur or Enter), as does a
 * pause in typing under a `TypingDelay`, and an outside change shows up
 * while the user is not typing. Text still waiting for its pause is sent
 * when the field goes away (another part shown).
 */
export function useDraft(value: string, onChange: (answer: string) => void) {
  const delay = useContext(TypingDelay);
  const [draft, setDraft] = useState(value);
  const typing = useRef(false);
  const latest = useRef({ value, onChange });
  const waiting = useRef<{ text: string; timer: ReturnType<typeof setTimeout> } | undefined>(
    undefined,
  );
  useEffect(() => {
    latest.current = { value, onChange };
  });
  useEffect(() => {
    if (!typing.current) {
      setDraft(value);
    }
  }, [value]);
  const send = (text: string) => {
    clearTimeout(waiting.current?.timer);
    waiting.current = undefined;
    if (text !== latest.current.value) {
      latest.current.onChange(text);
    }
  };
  useEffect(
    () => () => {
      if (waiting.current !== undefined) {
        send(waiting.current.text);
      }
    },
    [],
  );
  return {
    draft,
    type: (text: string) => {
      typing.current = true;
      setDraft(text);
      if (delay !== undefined) {
        clearTimeout(waiting.current?.timer);
        waiting.current = { text, timer: setTimeout(() => send(text), delay) };
      }
    },
    commit: () => {
      typing.current = false;
      send(draft);
    },
  };
}
