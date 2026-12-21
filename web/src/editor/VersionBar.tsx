import { Plural, Trans } from "@lingui/react/macro";
import { useState } from "react";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { type Exam, discardDraft, publishExam, startDraft } from "../api/generated/api.ts";
import { useChange } from "./useChange.ts";

/**
 * Publishes the draft (version N) once nothing is left to fix and every
 * change is saved; lessons keep the published version until then. In the
 * editor (`unsaved` given) a draft of a published exam may be thrown
 * away, after a question.
 */
export function PublishDraft({ exam, unsaved }: { exam: Exam; unsaved?: number }) {
  const change = useChange(exam.id);
  const version = exam.version;
  const problems = exam.problems.length;
  const blocked = problems > 0 || (unsaved ?? 0) > 0;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center">
        <div className="flex flex-1 flex-col gap-1">
          <p>
            {exam.status === "published" ? (
              <Trans>
                Draft of version {version}. Lessons keep the published version until you publish
                this one.
              </Trans>
            ) : (
              <Trans>
                Draft: students cannot get it yet. Check every section, then publish it.
              </Trans>
            )}
          </p>
          {problems > 0 ? (
            <p className="text-muted-foreground">
              <Plural
                value={problems}
                one="# problem to fix before publishing."
                other="# problems to fix before publishing."
              />
            </p>
          ) : null}
        </div>
        {unsaved !== undefined && version > 1 ? <DiscardDraft exam={exam} /> : null}
        <Button
          type="button"
          disabled={blocked || change.pending}
          onClick={() => void change.run(() => publishExam(exam.id))}
        >
          <Trans>Publish</Trans>
        </Button>
      </div>
      {change.failed ? (
        <Problem>
          <Trans>Publishing failed. Reload the page.</Trans>
        </Problem>
      ) : null}
    </div>
  );
}

/** Throws the draft away after a question; the exam goes back to its last version. */
function DiscardDraft({ exam }: { exam: Exam }) {
  const change = useChange(exam.id);
  const [asking, setAsking] = useState(false);
  const version = exam.version;
  const discard = async () => {
    if ((await change.run(() => discardDraft(exam.id))) !== null) {
      setAsking(false);
    }
  };
  return (
    <>
      <Button type="button" variant="outline" onClick={() => setAsking(true)}>
        <Trans>Discard the draft</Trans>
      </Button>
      <ConfirmDialog
        open={asking}
        onOpenChange={setAsking}
        title={<Trans>Discard draft version {version}?</Trans>}
        text={<Trans>Every change in it is lost. The exam goes back to its last version.</Trans>}
        keep={<Trans>Keep the draft</Trans>}
        act={<Trans>Discard the draft</Trans>}
        pending={change.pending}
        problem={
          change.failed ? <Trans>The draft was not discarded. Reload the page.</Trans> : null
        }
        onAct={() => void discard()}
      />
    </>
  );
}

/**
 * An exam with no draft: the version lessons use (or the last one) stays
 * as it is, and editing starts a new draft copied from it.
 */
export function StartEditing({ exam }: { exam: Exam }) {
  const change = useChange(exam.id);
  const version = exam.version;
  const next = version + 1;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-col gap-3 rounded-lg border p-4 sm:flex-row sm:items-center sm:justify-between">
        <p>
          {exam.state === "published" ? (
            <Trans>
              Version {version} is published and lessons use it. Editing makes version {next} as a
              draft; lessons keep version {version} until you publish the draft.
            </Trans>
          ) : (
            <Trans>
              Version {version} is not published. Editing makes version {next} as a draft.
            </Trans>
          )}
        </p>
        <Button
          type="button"
          disabled={change.pending}
          onClick={() => void change.run(() => startDraft(exam.id))}
        >
          <Trans>Edit as a new draft</Trans>
        </Button>
      </div>
      {change.failed ? (
        <Problem>
          <Trans>The draft was not started. Reload the page.</Trans>
        </Problem>
      ) : null}
    </div>
  );
}
