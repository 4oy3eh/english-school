import { useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useRef, useState } from "react";
import {
  type Student,
  getListDecksQueryKey,
  useAddCard,
  useCreateDeck,
  useListDecks,
  useListStudents,
} from "../api/generated/api.ts";
import { ServerProblem } from "./ServerProblem.tsx";

/**
 * The teacher picks or creates a deck (a topic given to some students) and
 * adds cards to it quickly: word, Tab, translation, Enter.
 */
export function TeacherCardsPage() {
  const decks = useListDecks();
  const students = useListStudents();
  const [deckId, setDeckId] = useState<number | null>(null);

  if (decks.isPending || students.isPending) {
    return <p>Loading…</p>;
  }
  if (decks.isError || students.isError) {
    return <p role="alert">The server cannot be reached. Reload the page.</p>;
  }
  const status: number = decks.data.status;
  if (decks.data.status !== 200 || students.data.status !== 200) {
    return <ServerProblem status={status} forRole="teacher" />;
  }
  const deck = decks.data.data.find((each) => each.id === deckId);
  return (
    <section>
      <h2>Cards</h2>
      <label>
        Deck
        <select
          value={deckId ?? ""}
          onChange={(event) => setDeckId(event.target.value ? Number(event.target.value) : null)}
        >
          <option value="">New deck…</option>
          {decks.data.data.map((each) => (
            <option key={each.id} value={each.id}>
              {each.title} ({each.cards} cards)
            </option>
          ))}
        </select>
      </label>
      {deck ? (
        <QuickAdd key={deck.id} deckId={deck.id} />
      ) : (
        <NewDeckForm students={students.data.data} onCreated={setDeckId} />
      )}
    </section>
  );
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
  const queryClient = useQueryClient();
  const createDeck = useCreateDeck({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 201) {
          await queryClient.invalidateQueries({ queryKey: getListDecksQueryKey() });
          onCreated(response.data.id);
        }
      },
    },
  });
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
    <form onSubmit={submit}>
      <label>
        Topic
        <input value={title} onChange={(event) => setTitle(event.target.value)} required />
      </label>
      <fieldset>
        <legend>Students</legend>
        {students.map((student) => (
          <label key={student.id}>
            <input
              type="checkbox"
              checked={chosen.has(student.id)}
              onChange={() => toggle(student.id)}
            />
            {student.username}
          </label>
        ))}
      </fieldset>
      <button type="submit" disabled={createDeck.isPending}>
        Create deck
      </button>
      {(createDeck.isError || (createDeck.data && createDeck.data.status !== 201)) && (
        <p role="alert">The deck was not created. Try again.</p>
      )}
    </form>
  );
}

/** Word and translation; Enter adds the card and goes back to the word. */
function QuickAdd({ deckId }: { deckId: number }) {
  const [front, setFront] = useState("");
  const [back, setBack] = useState("");
  const [added, setAdded] = useState<string[]>([]);
  const frontInput = useRef<HTMLInputElement>(null);
  const queryClient = useQueryClient();
  const addCard = useAddCard({
    mutation: {
      onSuccess: async (response, variables) => {
        if (response.status !== 201) {
          return;
        }
        setAdded([`${variables.data.front} → ${variables.data.back}`, ...added]);
        setFront("");
        setBack("");
        frontInput.current?.focus();
        await queryClient.invalidateQueries({ queryKey: getListDecksQueryKey() });
      },
    },
  });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    addCard.mutate({ id: deckId, data: { front, back } });
  };

  return (
    <form onSubmit={submit}>
      <input
        ref={frontInput}
        value={front}
        onChange={(event) => setFront(event.target.value)}
        aria-label="Word"
        placeholder="Word"
        autoFocus
        required
      />
      <input
        value={back}
        onChange={(event) => setBack(event.target.value)}
        aria-label="Translation"
        placeholder="Translation"
        required
      />
      <button type="submit" disabled={addCard.isPending}>
        Add
      </button>
      {(addCard.isError || (addCard.data && addCard.data.status !== 201)) && (
        <p role="alert">The card was not added. Try again.</p>
      )}
      <ul>
        {added.map((card, index) => (
          <li key={added.length - index}>{card}</li>
        ))}
      </ul>
    </form>
  );
}
