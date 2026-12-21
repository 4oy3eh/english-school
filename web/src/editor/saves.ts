/**
 * Autosave of the editor's blocks (the exam's title, a section, an item):
 * each block keeps what the teacher typed, sends it a second after the
 * typing stops or when focus leaves the block, and reports to the page's
 * registry, which the unsaved-changes guard and the section switch read.
 */
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

/** How long after the last keystroke a block is saved, in milliseconds. */
const SAVE_DELAY = 1000;

/** Where a block's changes stand. */
type SaveStatus = "saved" | "pending" | "saving" | "failed";

/** What a block tells the registry. */
interface BlockState {
  /** Whether what it shows differs from what the server has. */
  unsaved: boolean;
  /** Sends its changes now; resolves to whether the server took them. */
  flush: () => Promise<boolean>;
}

/** The blocks of one editor page and what they have not saved yet. */
export class SaveRegistry {
  private readonly blocks = new Map<string, BlockState>();
  private readonly listeners = new Set<() => void>();
  private unsavedCount = 0;

  /** Sets block `key`'s state; `null` when it is gone. */
  report(key: string, state: BlockState | null): void {
    if (state === null) {
      this.blocks.delete(key);
    } else {
      this.blocks.set(key, state);
    }
    const count = [...this.blocks.values()].filter((block) => block.unsaved).length;
    if (count !== this.unsavedCount) {
      this.unsavedCount = count;
      for (const listener of this.listeners) {
        listener();
      }
    }
  }

  /** Number of blocks with changes the server does not have. */
  unsaved = (): number => this.unsavedCount;

  /** Calls `listener` when {@link unsaved} changes; returns the unsubscribe. */
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  /** Sends every block's changes; resolves to whether all were taken. */
  async flushAll(): Promise<boolean> {
    const results = await Promise.all([...this.blocks.values()].map((block) => block.flush()));
    return results.every(Boolean);
  }
}

/** The registry of the editor page around a block. */
export const SavesContext = createContext<SaveRegistry | null>(null);

/** The page's registry; a block outside an editor page is a mistake. */
export function useSaveRegistry(): SaveRegistry {
  const registry = useContext(SavesContext);
  if (registry === null) {
    throw new Error("useSaveRegistry outside an editor page");
  }
  return registry;
}

/** Number of blocks of the page with changes the server does not have. */
export function useUnsavedCount(): number {
  const registry = useSaveRegistry();
  return useSyncExternalStore(registry.subscribe, registry.unsaved);
}

/** A block's save: its status, a save now, and whether it ever saved. */
export interface Autosave {
  /** Where its changes stand. */
  status: SaveStatus;
  /** Whether a change of this block reached the server (shows "Saved"). */
  savedOnce: boolean;
  /** Sends the changes now (focus left the block, "Retry"). */
  flush: () => Promise<boolean>;
}

/**
 * Saves `value` through `save` a second after it stops changing, one save
 * at a time; `save` resolves to whether the server took it. Block `key`
 * reports to the page's registry, and a block that goes away (another
 * section picked) sends what it has left.
 */
export function useAutosave<T>(
  key: string,
  value: T,
  save: (value: T) => Promise<boolean>,
): Autosave {
  const registry = useSaveRegistry();
  const text = JSON.stringify(value);
  const [savedText, setSavedText] = useState(text);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [savedOnce, setSavedOnce] = useState(false);
  const latest = useRef({ value, text, save });
  const stored = useRef(text);
  const chain = useRef(Promise.resolve(true));
  useEffect(() => {
    latest.current = { value, text, save };
  });

  const flush = useCallback((): Promise<boolean> => {
    chain.current = chain.current.then(async () => {
      const sending = latest.current;
      if (sending.text === stored.current) {
        return true;
      }
      setSaving(true);
      const taken = await sending.save(sending.value).catch(() => false);
      setSaving(false);
      setFailed(!taken);
      if (taken) {
        stored.current = sending.text;
        setSavedText(sending.text);
        setSavedOnce(true);
      }
      return taken;
    });
    return chain.current;
  }, []);

  const unsaved = text !== savedText;
  useEffect(() => {
    if (!unsaved) {
      return;
    }
    const timer = setTimeout(() => void flush(), SAVE_DELAY);
    return () => clearTimeout(timer);
  }, [text, unsaved, flush]);
  useEffect(() => registry.report(key, { unsaved, flush }), [registry, key, unsaved, flush]);
  useEffect(
    () => () => {
      void flush();
      registry.report(key, null);
    },
    [registry, key, flush],
  );
  return {
    status: statusOf(unsaved, saving, failed),
    savedOnce,
    flush,
  };
}

/** The status shown for a block. */
function statusOf(unsaved: boolean, saving: boolean, failed: boolean): SaveStatus {
  if (saving) {
    return "saving";
  }
  if (failed) {
    return "failed";
  }
  return unsaved ? "pending" : "saved";
}
