import { plural } from "@lingui/core/macro";
import { Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { type FormEvent, useRef, useState } from "react";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  type Deck,
  type Student,
  getListDecksQueryKey,
  useAddCard,
  useCreateDeck,
  useListDecks,
  useListStudents,
} from "../api/generated/api.ts";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";

/** The select's value for "make a new deck". */
const NEW_DECK = "";

/**
 * The teacher picks or creates a deck (a topic given to some students) and
 * adds cards to it quickly: word, Tab, translation, Enter.
 */
export function TeacherCardsPage() {
  const decks = useListDecks();
  const students = useListStudents();
  const [deckId, setDeckId] = useState<number | null>(null);

  if (decks.isPending || students.isPending) {
    return <Loading />;
  }
  if (decks.isError || students.isError) {
    return <Unreachable />;
  }
  const status: number = decks.data.status;
  if (decks.data.status !== 200 || students.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  const deck = decks.data.data.find((each) => each.id === deckId);
  return (
    <div className="flex max-w-2xl flex-col gap-6">
      <h1 className="text-2xl font-semibold">
        <Trans>Flashcards</Trans>
      </h1>
      <DeckPicker decks={decks.data.data} deckId={deckId} onPick={setDeckId} />
      {deck ? (
        <QuickAdd key={deck.id} deckId={deck.id} />
      ) : (
        <NewDeckForm students={students.data.data} onCreated={setDeckId} />
      )}
    </div>
  );
}

/** The decks with their card counts, and "New deck…" first. */
function DeckPicker({
  decks,
  deckId,
  onPick,
}: {
  decks: Deck[];
  deckId: number | null;
  onPick: (deckId: number | null) => void;
}) {
  const { t } = useLingui();
  const deckLabel = (title: string, cards: number) =>
    t`${title} (${plural(cards, { one: "# card", other: "# cards" })})`;
  // An array, not an object: an object puts the numeric ids first, in
  // ascending order, ahead of "New deck…" and against the newest-first list.
  const items = [
    { value: NEW_DECK, label: t`New deck…` },
    ...decks.map((each) => ({ value: String(each.id), label: deckLabel(each.title, each.cards) })),
  ];
  const pick = (value: string | null) => {
    onPick(value ? Number(value) : null);
  };
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor="deck-picker">
        <Trans>Deck</Trans>
      </Label>
      <Select
        items={items}
        value={deckId === null ? NEW_DECK : String(deckId)}
        onValueChange={pick}
      >
        <SelectTrigger id="deck-picker" className="w-full sm:w-80">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {items.map(({ value, label }) => (
            <SelectItem key={value} value={value}>
              {label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

/** A checkbox per student; the ticked ones get the deck. */
function StudentFieldset({
  students,
  chosen,
  onToggle,
}: {
  students: Student[];
  chosen: Set<number>;
  onToggle: (id: number) => void;
}) {
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Students</Trans>
      </legend>
      {students.map((student) => (
        <Label key={student.id} className="font-normal">
          <Checkbox checked={chosen.has(student.id)} onCheckedChange={() => onToggle(student.id)} />
          {student.username}
        </Label>
      ))}
    </fieldset>
  );
}

/** Creates a deck, refreshes the deck list, then hands over the new id. */
function useCreateDeckThen(onCreated: (deckId: number) => void) {
  const queryClient = useQueryClient();
  return useCreateDeck({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 201) {
          await queryClient.invalidateQueries({ queryKey: getListDecksQueryKey() });
          onCreated(response.data.id);
        }
      },
    },
  });
}

/** Title and students of a new deck; selects the deck once it exists. */
function NewDeckForm({
  students,
  onCreated,
}: {
  students: Student[];
  onCreated: (deckId: number) => void;
}) {
  const [title, setTitle] = useState("");
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const createDeck = useCreateDeckThen(onCreated);
  const toggle = (id: number) => {
    const next = new Set(chosen);
    if (!next.delete(id)) {
      next.add(id);
    }
    setChosen(next);
  };
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    createDeck.mutate({ data: { title, student_ids: [...chosen] } });
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <TextField
        id="deck-title"
        label={<Trans>Topic</Trans>}
        value={title}
        onChange={(event) => setTitle(event.target.value)}
        required
      />
      <StudentFieldset students={students} chosen={chosen} onToggle={toggle} />
      <div>
        <Button type="submit" disabled={createDeck.isPending}>
          <Trans>Create deck and add words</Trans>
        </Button>
      </div>
      {(createDeck.isError || (createDeck.data && createDeck.data.status !== 201)) && (
        <Problem>
          <Trans>The deck was not created. Try again.</Trans>
        </Problem>
      )}
    </form>
  );
}

/** The cards added in this visit, newest first. */
function AddedCards({ added }: { added: string[] }) {
  return (
    <ul className="flex flex-col divide-y">
      {added.map((card, index) => (
        <li key={added.length - index} className="py-2">
          {card}
        </li>
      ))}
    </ul>
  );
}

/**
 * Adds a card; once the server has it, `onAdded` runs (clear the fields,
 * back to the word) and then the deck list is refreshed.
 */
function useAddCardThen(onAdded: (front: string, back: string) => void) {
  const queryClient = useQueryClient();
  return useAddCard({
    mutation: {
      onSuccess: async (response, variables) => {
        if (response.status !== 201) {
          return;
        }
        onAdded(variables.data.front, variables.data.back);
        await queryClient.invalidateQueries({ queryKey: getListDecksQueryKey() });
      },
    },
  });
}

/** Word and translation; Enter adds the card and goes back to the word. */
function QuickAdd({ deckId }: { deckId: number }) {
  const [front, setFront] = useState("");
  const [back, setBack] = useState("");
  const [added, setAdded] = useState<string[]>([]);
  const frontInput = useRef<HTMLInputElement>(null);
  const addCard = useAddCardThen((addedFront, addedBack) => {
    setAdded([`${addedFront} → ${addedBack}`, ...added]);
    setFront("");
    setBack("");
    frontInput.current?.focus();
  });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    addCard.mutate({ id: deckId, data: { front, back } });
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end">
        <TextField
          id="card-front"
          label={<Trans>Word</Trans>}
          className="sm:flex-1"
          ref={frontInput}
          value={front}
          onChange={(event) => setFront(event.target.value)}
          // oxlint-disable-next-line jsx-a11y/no-autofocus -- keyboard flow of card entry: word, Tab, translation, Enter, and the word again
          autoFocus
          required
        />
        <TextField
          id="card-back"
          label={<Trans>Translation</Trans>}
          className="sm:flex-1"
          value={back}
          onChange={(event) => setBack(event.target.value)}
          required
        />
        <Button type="submit" disabled={addCard.isPending}>
          <Plus aria-hidden />
          <Trans>Add</Trans>
        </Button>
      </div>
      {(addCard.isError || (addCard.data && addCard.data.status !== 201)) && (
        <Problem>
          <Trans>The card was not added. Try again.</Trans>
        </Problem>
      )}
      <AddedCards added={added} />
    </form>
  );
}
