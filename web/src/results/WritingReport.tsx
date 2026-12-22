import { Plural, Trans, useLingui } from "@lingui/react/macro";
import type { Work, WorkMark } from "../api/generated/api.ts";
import { countWords } from "../exam/items/words.ts";
import { marksText } from "./marks.ts";

/** A writing task of the work with its section's title. */
interface Task {
  /** Item id. */
  id: number;
  /** The section's title, such as "Writing Part 1". */
  section: string;
  /** The task. */
  prompt: string;
  /** What the text must cover. */
  bullets: string[];
  /** Fewest words asked for. */
  wordMin: number;
}

/**
 * The report's writing: each task the student wrote or that counts, with
 * the task, the student's text, its words and its mark. A task of a
 * "choose one" group left blank while another counts is left out.
 */
export function WritingReport({ work }: { work: Work }) {
  const marks = new Map(work.marks.map((mark) => [mark.item_id, mark]));
  const answers = new Map(work.answers.map((answer) => [answer.item_id, answer.answer]));
  const tasks = writingTasks(work).filter((task) => marks.get(task.id)?.choice !== "unchosen");
  if (tasks.length === 0) {
    return null;
  }
  return (
    <section className="flex flex-col gap-4">
      <h2 className="text-xl font-semibold">
        <Trans>Writing</Trans>
      </h2>
      {tasks.map((task) => (
        <WritingTask
          key={task.id}
          task={task}
          text={answers.get(task.id) ?? ""}
          mark={work.marked ? marks.get(task.id) : undefined}
        />
      ))}
    </section>
  );
}

/** The writing tasks of the work's sections, in order. */
function writingTasks(work: Work): Task[] {
  return work.sections.flatMap((section) =>
    section.items.flatMap(({ id, item }) =>
      item.item_type === "open_writing"
        ? [
            {
              id,
              section: section.title,
              prompt: item.prompt,
              bullets: item.bullet_points,
              wordMin: item.word_min,
            },
          ]
        : [],
    ),
  );
}

/** One task: what was asked, what the student wrote, its words and mark. */
function WritingTask({
  task,
  text,
  mark,
}: {
  task: Task;
  text: string;
  mark: WorkMark | undefined;
}) {
  const words = countWords(text);
  return (
    <div className="flex flex-col gap-2 break-inside-avoid">
      <h3 className="font-semibold">{task.section}</h3>
      <p className="whitespace-pre-wrap">{task.prompt}</p>
      {task.bullets.length > 0 ? (
        <ul className="list-disc ps-6">
          {task.bullets.map((bullet) => (
            <li key={bullet}>{bullet}</li>
          ))}
        </ul>
      ) : null}
      {text.trim() === "" ? (
        <p className="text-muted-foreground">
          <Trans>Not written.</Trans>
        </p>
      ) : (
        <>
          <p className="rounded-md border p-3 whitespace-pre-wrap wrap-anywhere">{text}</p>
          <p className="text-muted-foreground">
            <Plural value={words} one="# word" other="# words" />
            {task.wordMin > 0 ? (
              <>
                {" · "}
                <Trans>at least {task.wordMin} asked</Trans>
              </>
            ) : null}
          </p>
        </>
      )}
      <MarkLine mark={mark} />
    </div>
  );
}

/** The task's mark, or why it has none. */
function MarkLine({ mark }: { mark: WorkMark | undefined }) {
  const { i18n } = useLingui();
  if (mark === undefined) {
    return null;
  }
  if (mark.choice === "extra") {
    return (
      <p>
        <Trans>Not counted: another task of this part counts.</Trans>
      </p>
    );
  }
  if (mark.awarded === null || mark.awarded === undefined) {
    return (
      <p>
        <Trans>Not marked yet.</Trans>
      </p>
    );
  }
  const given = marksText(mark.awarded, i18n.locale);
  const most = marksText(mark.max, i18n.locale);
  return (
    <p className="font-medium">
      <Trans>
        Mark: {given} of {most}
      </Trans>
    </p>
  );
}
