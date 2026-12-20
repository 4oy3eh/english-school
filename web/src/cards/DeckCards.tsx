import { Trans, useLingui } from "@lingui/react/macro";
import { Check, Plus, Trash2 } from "lucide-react";
import { type FormEvent, useRef, useState } from "react";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  type Card,
  useAddCards,
  useChangeCard,
  useListCards,
  useRemoveCard,
} from "../api/generated/api.ts";
import { CardFields } from "./CardFields.tsx";
import { useRefreshDeck } from "./refresh.ts";

/**
 * A deck's cards as blocks, each editable, and an empty card under the last
 * one: word, Tab or Enter, translation, Enter or "Add card", and the next.
 */
export function DeckCards({ deckId }: { deckId: number }) {
  const cards = useListCards(deckId);
  if (cards.isPending) {
    return <Loading />;
  }
  if (cards.isError) {
    return <Unreachable />;
  }
  if (cards.data.status !== 200) {
    return <ServerProblem status={cards.data.status} forRole="teacher" />;
  }
  const list = cards.data.data;
  return (
    <section aria-labelledby="deck-cards" className="flex flex-col gap-2">
      <h2 id="deck-cards" className="text-lg font-semibold">
        <Trans>Cards</Trans>
      </h2>
      <ol className="flex flex-col divide-y">
        {list.map((card, index) => (
          <li key={card.id} className="py-3">
            <SavedCard deckId={deckId} card={card} number={index + 1} />
          </li>
        ))}
        <li className="py-3">
          <NewCard deckId={deckId} />
        </li>
      </ol>
    </section>
  );
}

/** What happened to the last change of a card. */
type SaveState = "idle" | "saved" | "empty" | "failed";

/**
 * A card's fields and its save: on `save` (focus left a field) a changed
 * card with both sides goes to the server; `state` says how it went.
 */
function useCardEdit(deckId: number, card: Card) {
  const [front, setFront] = useState(card.front);
  const [back, setBack] = useState(card.back);
  const [saved, setSaved] = useState({ front: card.front, back: card.back });
  const [state, setSaveState] = useState<SaveState>("idle");
  const change = useChangeCard();
  const save = () => {
    const next = { front: front.trim(), back: back.trim() };
    if (next.front === saved.front && next.back === saved.back) {
      return;
    }
    if (!next.front || !next.back) {
      setSaveState("empty");
      return;
    }
    change.mutate(
      { id: deckId, cardId: card.id, data: next },
      {
        onSuccess: (response) => {
          setSaveState(response.status === 204 ? "saved" : "failed");
          if (response.status === 204) {
            setSaved(next);
          }
        },
        onError: () => setSaveState("failed"),
      },
    );
  };
  const typed = (setter: (value: string) => void) => (value: string) => {
    setter(value);
    setSaveState("idle");
  };
  return { front, back, saved, state, save, onFront: typed(setFront), onBack: typed(setBack) };
}

/** A card of the deck: saved when focus leaves a changed field; removable. */
function SavedCard({ deckId, card, number }: { deckId: number; card: Card; number: number }) {
  const { t } = useLingui();
  const edit = useCardEdit(deckId, card);
  const backInput = useRef<HTMLTextAreaElement>(null);
  const refresh = useRefreshDeck(deckId);
  const remove = useRemoveCard({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 204) {
          await refresh();
        }
      },
    },
  });
  const removeFailed = remove.isError || (remove.data !== undefined && remove.data.status !== 204);
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-start gap-2">
        <CardFields
          idPrefix={`card-${card.id}`}
          name={t`Card ${number}`}
          front={edit.front}
          back={edit.back}
          onFront={edit.onFront}
          onBack={edit.onBack}
          backRef={backInput}
          onFrontEnter={() => backInput.current?.focus()}
          onBackEnter={() => backInput.current?.blur()}
          onBlur={edit.save}
        />
        <RemoveCardDialog
          front={edit.saved.front}
          onRemove={() => remove.mutate({ id: deckId, cardId: card.id })}
        />
      </div>
      <SaveNotice state={edit.state} removeFailed={removeFailed} />
    </div>
  );
}

/** "Saved", or what went wrong with the card. */
function SaveNotice({ state, removeFailed }: { state: SaveState; removeFailed: boolean }) {
  if (removeFailed) {
    return (
      <Problem>
        <Trans>The card was not removed. Try again.</Trans>
      </Problem>
    );
  }
  if (state === "empty") {
    return (
      <Problem>
        <Trans>A card needs a word and a translation. It is not saved yet.</Trans>
      </Problem>
    );
  }
  if (state === "failed") {
    return (
      <Problem>
        <Trans>The change was not saved. Edit the field again.</Trans>
      </Problem>
    );
  }
  return state === "saved" ? (
    <output className="flex items-center gap-1 text-xs text-muted-foreground">
      <Check aria-hidden className="size-3.5" />
      <Trans>Saved</Trans>
    </output>
  ) : null;
}

/** The remove button; asks first, since students study the card. */
function RemoveCardDialog({ front, onRemove }: { front: string; onRemove: () => void }) {
  const { t } = useLingui();
  return (
    <AlertDialog>
      <AlertDialogTrigger
        className={buttonVariants({ variant: "ghost", size: "icon" })}
        aria-label={t`Remove the card “${front}”`}
      >
        <Trash2 aria-hidden />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            <Trans>Remove the card “{front}”?</Trans>
          </AlertDialogTitle>
          <AlertDialogDescription>
            <Trans>Students stop seeing it. Their answers to it are kept.</Trans>
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>
            <Trans>Keep the card</Trans>
          </AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onRemove}>
            <Trans>Remove the card</Trans>
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/**
 * The empty card under the last one. A missing side gets the focus; once
 * the server has the card, the fields clear and the word has the focus.
 */
function NewCard({ deckId }: { deckId: number }) {
  const { t } = useLingui();
  const [front, setFront] = useState("");
  const [back, setBack] = useState("");
  const frontInput = useRef<HTMLInputElement>(null);
  const backInput = useRef<HTMLTextAreaElement>(null);
  const refresh = useRefreshDeck(deckId);
  const add = useAddCards({
    mutation: {
      onSuccess: async (response) => {
        if (response.status !== 201) {
          return;
        }
        await refresh();
        setFront("");
        setBack("");
        frontInput.current?.focus();
      },
    },
  });
  const form = useRef<HTMLFormElement>(null);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!front.trim()) {
      frontInput.current?.focus();
    } else if (!back.trim()) {
      backInput.current?.focus();
    } else if (!add.isPending) {
      add.mutate({ id: deckId, data: { cards: [{ front, back }] } });
    }
  };
  return (
    <form ref={form} onSubmit={submit} className="flex flex-col gap-3">
      <div className="flex items-start gap-2">
        <CardFields
          idPrefix="new-card"
          name={t`New card`}
          front={front}
          back={back}
          onFront={setFront}
          onBack={setBack}
          frontRef={frontInput}
          backRef={backInput}
          onFrontEnter={() => backInput.current?.focus()}
          onBackEnter={() => form.current?.requestSubmit()}
          focusWord
        />
        {/* The saved cards' remove column, so the fields line up. */}
        <span aria-hidden className="size-8 shrink-0" />
      </div>
      <div>
        <Button type="submit" variant="outline" disabled={add.isPending}>
          <Plus aria-hidden />
          <Trans>Add card</Trans>
        </Button>
      </div>
      {(add.isError || (add.data && add.data.status !== 201)) && (
        <Problem>
          <Trans>The card was not added. Try again.</Trans>
        </Problem>
      )}
    </form>
  );
}
