import { Plural, Trans } from "@lingui/react/macro";
import { FileUp } from "lucide-react";
import { type ChangeEvent, useRef, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useAddCards } from "../api/generated/api.ts";
import { type DeckFile, MAX_FILE_CARDS, type UnreadLine, parseDeckFile } from "./deckFile.ts";
import { useRefreshDeck } from "./refresh.ts";

/** A chosen file and what it holds. */
interface ReadFile {
  /** The file's name. */
  name: string;
  /** Its cards and unread lines. */
  read: DeckFile;
}

/**
 * Cards from a file: the browser reads it, a preview shows the new cards
 * and the lines it could not read, and nothing is added before the teacher
 * confirms (domain rule 1).
 */
export function CardImport({ deckId }: { deckId: number }) {
  const [file, setFile] = useState<ReadFile | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  const refresh = useRefreshDeck(deckId);
  const add = useAddCards({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 201) {
          setFile(null);
          await refresh();
        }
      },
    },
  });
  const pick = (event: ChangeEvent<HTMLInputElement>) => {
    const chosen = event.target.files?.[0];
    // Cleared, so the same file can be chosen again after a fix.
    event.target.value = "";
    if (!chosen) {
      return;
    }
    add.reset();
    chosen.text().then(
      (text) => {
        setUnreadable(false);
        setFile({ name: chosen.name, read: parseDeckFile(text) });
      },
      () => setUnreadable(true),
    );
  };
  return (
    <div className="flex flex-col gap-3">
      <FileField onPick={pick} />
      {unreadable && (
        <Problem>
          <Trans>The file could not be read. Choose it again.</Trans>
        </Problem>
      )}
      {file && (
        <FilePreview
          file={file}
          pending={add.isPending}
          onAdd={() => add.mutate({ id: deckId, data: { cards: file.read.cards } })}
          onDrop={() => setFile(null)}
        />
      )}
      {(add.isError || (add.data && add.data.status !== 201)) && (
        <Problem>
          <Trans>The cards were not added. Try again.</Trans>
        </Problem>
      )}
    </div>
  );
}

/**
 * A button that opens the file chooser, and what the file must look like.
 * The browser's own file control is hidden: its words follow the browser's
 * language, not the app's.
 */
function FileField({ onPick }: { onPick: (event: ChangeEvent<HTMLInputElement>) => void }) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <div className="flex flex-col gap-2">
      <div>
        <Button
          variant="outline"
          aria-describedby="card-file-hint"
          onClick={() => input.current?.click()}
        >
          <FileUp aria-hidden />
          <Trans>Add cards from a file…</Trans>
        </Button>
      </div>
      <Input
        ref={input}
        type="file"
        className="hidden"
        accept=".txt,.tsv,.csv,text/plain,text/tab-separated-values,text/csv"
        onChange={onPick}
      />
      <p id="card-file-hint" className="text-sm text-muted-foreground">
        <Trans>
          A .txt, .tsv or .csv file, one card per line: the word, a tab, the translation. Quizlet
          exports this.
        </Trans>
      </p>
    </div>
  );
}

/** The cards a file would add, the lines it could not read, and the choice. */
function FilePreview({
  file,
  pending,
  onAdd,
  onDrop,
}: {
  file: ReadFile;
  pending: boolean;
  onAdd: () => void;
  onDrop: () => void;
}) {
  const { cards, unread } = file.read;
  const tooMany = cards.length > MAX_FILE_CARDS;
  return (
    <section aria-labelledby="file-preview" className="flex flex-col gap-3 rounded-lg border p-3">
      <h2 id="file-preview" className="text-lg font-semibold">
        <Trans>New cards from “{file.name}”</Trans>
      </h2>
      {cards.length > 0 ? (
        <ol className="flex flex-col divide-y text-sm">
          {cards.map((card, index) => (
            <li key={index} className="grid grid-cols-2 gap-2 py-1">
              <span>{card.front}</span>
              <span>{card.back}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p>
          <Trans>The file has no cards.</Trans>
        </p>
      )}
      {unread.length > 0 && <UnreadLines lines={unread} />}
      {tooMany && (
        <Problem>
          <Trans>A file adds at most {MAX_FILE_CARDS} cards. Split it into smaller files.</Trans>
        </Problem>
      )}
      <div className="flex flex-wrap gap-2">
        <Button onClick={onAdd} disabled={cards.length === 0 || tooMany || pending}>
          <Plural value={cards.length} one="Add # card" other="Add # cards" />
        </Button>
        <Button variant="outline" onClick={onDrop}>
          <Trans>Don’t add</Trans>
        </Button>
      </div>
    </section>
  );
}

/** The lines of the file that are not cards, by line number. */
function UnreadLines({ lines }: { lines: UnreadLine[] }) {
  return (
    <div className="flex flex-col gap-1">
      <h3 className="font-medium">
        <Trans>Lines not read</Trans>
      </h3>
      <p className="text-sm text-muted-foreground">
        <Trans>Each line needs the word, a tab and the translation. These are left out.</Trans>
      </p>
      <ul className="flex flex-col text-sm">
        {lines.map(({ line, text }) => (
          <li key={line} className="break-all">
            <Trans>
              Line {line}: {text}
            </Trans>
          </li>
        ))}
      </ul>
    </div>
  );
}
