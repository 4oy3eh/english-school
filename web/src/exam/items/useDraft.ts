import { useEffect, useRef, useState } from "react";

/**
 * The text a user is typing into a field whose answer lives outside it:
 * `commit` sends the text when it changed (on blur or Enter), and an outside
 * change shows up while the user is not typing.
 */
export function useDraft(value: string, onChange: (answer: string) => void) {
  const [draft, setDraft] = useState(value);
  const typing = useRef(false);
  useEffect(() => {
    if (!typing.current) {
      setDraft(value);
    }
  }, [value]);
  return {
    draft,
    type: (text: string) => {
      typing.current = true;
      setDraft(text);
    },
    commit: () => {
      typing.current = false;
      if (draft !== value) {
        onChange(draft);
      }
    },
  };
}
