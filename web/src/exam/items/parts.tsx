import { Plural, Trans } from "@lingui/react/macro";
import { CircleCheck } from "lucide-react";
import { type ReactNode, useContext } from "react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { Item, PublicItem } from "../../api/generated/api.ts";
import { IMAGE, assetUrl } from "../assets.ts";
import { ZoomImage } from "../ZoomImage.tsx";
import { QuestionPictureClass } from "./pictureSize.ts";
import { useDraft } from "./useDraft.ts";

/** A question of one type as the student's test gives it: without its key. */
export type PublicOf<T extends PublicItem["item_type"]> = Extract<PublicItem, { item_type: T }>;

/** A question of one type with its key, rubric and marks (the teacher's pages, a lesson). */
export type KeyedOf<T extends Item["item_type"]> = Extract<Item, { item_type: T }>;

/** What every answer field of an item gets: its name, value and handlers. */
export interface FieldProps {
  /** The field's name and id (`item-<id>`). */
  name: string;
  /** The answer shown ("" for none). */
  value: string;
  /** The user gave or changed the answer. */
  onChange: (answer: string) => void;
  /** Whether the user may change the answer now. */
  disabled: boolean;
  /** Shown to be read, not changed (a teacher reading a student's work): text stays at full contrast. */
  readOnly?: boolean;
}

/** Pictures by asset id, each enlarged by a tap; `className` sizes them. */
export function Images({
  examId,
  names,
  className = IMAGE,
}: {
  examId: number;
  names: string[] | undefined;
  className?: string;
}) {
  return (names ?? []).map((name) => (
    <ZoomImage key={name} src={assetUrl(examId, name)} className={className} />
  ));
}

/** A question's own picture, sized as its section says (`QuestionPictureClass`). */
export function QuestionImage({ examId, name }: { examId: number; name: string }) {
  const className = useContext(QuestionPictureClass);
  return <ZoomImage src={assetUrl(examId, name)} className={className} />;
}

/**
 * A question's prompt as the label of its field, then the field, the
 * answer key if given, and `after` it (more of the key, the marks). No
 * `prompt`: the field carries it itself (a gap inside its sentence).
 */
export function PromptedField({
  name,
  prompt,
  answer,
  after,
  children,
}: {
  name: string;
  prompt: string | undefined;
  answer: string | undefined;
  after?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="flex flex-col gap-2">
      {prompt === undefined ? null : (
        <Label htmlFor={name} className="block leading-normal font-normal whitespace-pre-wrap">
          {prompt}
        </Label>
      )}
      {children}
      {answer === undefined ? null : <Answer text={answer} />}
      {after}
    </div>
  );
}

/**
 * A text field whose answer lives outside it: the typed text is sent when
 * the field loses focus or on Enter. Labelled by a `Label` for `name`, or
 * by `aria-label`. It asks the keyboard for no suggestions, autocorrect,
 * capitals or spelling marks: spelling is what the task tests, as in
 * Cambridge's computer-based exam (`docs/DECISIONS.md`, "How the text
 * arrived"); a phone's keyboard may still ignore it.
 */
export function TextField({
  name,
  value,
  onChange,
  disabled,
  readOnly = false,
  numeric = false,
  className = "max-w-xs",
  ...described
}: FieldProps & {
  numeric?: boolean;
  className?: string;
  "aria-label"?: string;
  "aria-describedby"?: string;
}) {
  const { draft, type, commit } = useDraft(value, onChange);
  return (
    <Input
      id={name}
      type="text"
      name={name}
      autoComplete="off"
      autoCorrect="off"
      autoCapitalize="off"
      spellCheck={false}
      inputMode={numeric ? "numeric" : "text"}
      disabled={disabled && !readOnly}
      readOnly={readOnly}
      value={draft}
      className={className}
      onChange={(event) => type(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        }
      }}
      {...described}
    />
  );
}

/**
 * The teacher's line under an item in the preview: its marks, then any
 * notes (`·` between them).
 */
export function ItemMeta({ points, notes = [] }: { points: number; notes?: string[] }) {
  return (
    <p className="text-sm text-muted-foreground">
      <Plural value={points} one="# mark" other="# marks" />
      {notes.map((note) => (
        <span key={note}> · {note}</span>
      ))}
    </p>
  );
}

/** The mark of the correct option in the answer key: an icon and a word. */
export function CorrectMark() {
  return (
    <span className="inline-flex items-center gap-1 font-medium">
      <CircleCheck aria-hidden className="size-4 text-success" />
      <Trans>correct</Trans>
    </span>
  );
}

/** An answer key under an item: an icon, the word "Answer" and the key. */
export function Answer({ text }: { text: string }) {
  return (
    <p className="flex items-center gap-1">
      <CircleCheck aria-hidden className="size-4 shrink-0 text-success" />
      <span>
        <Trans>Answer:</Trans> <strong className="font-semibold">{text}</strong>
      </span>
    </p>
  );
}

/** Why an item marked by a person has no answer field in a lesson. */
export function NotInLesson() {
  return (
    <p className="text-muted-foreground">
      <Trans>A teacher marks this task, so it is answered in an exam, not in a lesson.</Trans>
    </p>
  );
}
