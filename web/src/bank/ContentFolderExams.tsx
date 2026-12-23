import { Trans } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  type ContentExam,
  type ContentFolder,
  type UnreadableFolder,
  getGetContentFolderQueryKey,
  getListExamsQueryKey,
  type importFromContentFolderResponse,
  useGetContentFolder,
  useImportFromContentFolder,
} from "../api/generated/api.ts";
import { LEVEL_NAMES } from "../exam/levels.ts";

/**
 * "From the content folder" on the bank page: the exams in the school's
 * content folder, each imported as a draft with one button, or marked as
 * in the bank already.
 */
export function ContentFolderExams() {
  return (
    <section aria-labelledby="content-folder-heading" className="flex flex-col gap-3">
      <h2 id="content-folder-heading" className="text-xl font-semibold">
        <Trans>From the content folder</Trans>
      </h2>
      <FolderContents />
    </section>
  );
}

/** The folder once it is read, or why it is not. */
function FolderContents() {
  const folder = useGetContentFolder();
  if (folder.isPending) {
    return <Loading />;
  }
  if (folder.isError) {
    return <Unreachable />;
  }
  if (folder.data.status !== 200) {
    return <ServerProblem status={folder.data.status} forRole="teacher" />;
  }
  return <Folder folder={folder.data.data} />;
}

/** Where the folder is, with the way to change it, and its exams. */
function Folder({ folder }: { folder: ContentFolder }) {
  const importing = useImport();
  const empty = folder.exams.length === 0 && folder.unreadable.length === 0;
  return (
    <>
      <p className="text-muted-foreground">
        <span className="break-all">{folder.path}</span>{" "}
        <Link to="/teacher/settings/content" className="text-primary underline underline-offset-4">
          <Trans>Change the folder</Trans>
        </Link>
      </p>
      {folder.found ? null : (
        <p>
          <Trans>This folder has no exams folder. Choose the content folder in Settings.</Trans>
        </p>
      )}
      {folder.found && empty ? (
        <p>
          <Trans>No exams in the folder yet.</Trans>
        </p>
      ) : null}
      {empty ? null : (
        <ul className="flex flex-col divide-y rounded-lg border">
          {folder.exams.map((exam) => (
            <ExamEntry
              key={exam.folder}
              exam={exam}
              busy={importing.isPending}
              importing={importing.isPending && importing.variables?.data.folder === exam.folder}
              onImport={() => importing.mutate({ data: { folder: exam.folder } })}
            />
          ))}
          {folder.unreadable.map((entry) => (
            <UnreadableEntry key={entry.folder} entry={entry} />
          ))}
        </ul>
      )}
      <ImportProblem failed={importing.isError} response={importing.data} />
    </>
  );
}

/**
 * The import: after a success the bank and the folder are read again and
 * the draft opens in the preview.
 */
function useImport() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useImportFromContentFolder({
    mutation: {
      onSuccess: async (response) => {
        if (response.status !== 201) {
          return;
        }
        await Promise.all([
          queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() }),
          queryClient.invalidateQueries({ queryKey: getGetContentFolderQueryKey() }),
        ]);
        await navigate({
          to: "/teacher/exams/$examId",
          params: { examId: String(response.data.id) },
        });
      },
    },
  });
}

/** An exam of the folder: its title, level and folder, then "Import". */
function ExamEntry({
  exam,
  busy,
  importing,
  onImport,
}: {
  exam: ContentExam;
  busy: boolean;
  importing: boolean;
  onImport: () => void;
}) {
  const title = exam.title;
  return (
    <li className="flex flex-wrap items-center justify-between gap-2 p-3">
      <div className="flex flex-col">
        <span className="font-medium">{title}</span>
        <span className="text-muted-foreground">
          {LEVEL_NAMES[exam.level]} · {exam.folder}
        </span>
      </div>
      {exam.imported ? (
        <Badge variant="secondary">
          <Trans>In the bank</Trans>
        </Badge>
      ) : (
        <Button type="button" variant="outline" disabled={busy} onClick={onImport}>
          {importing ? <Trans>Importing…</Trans> : <Trans>Import</Trans>}
          <span className="sr-only">{title}</span>
        </Button>
      )}
    </li>
  );
}

/** A folder without a readable exam, and why. */
function UnreadableEntry({ entry }: { entry: UnreadableFolder }) {
  const reason = entry.reason;
  return (
    <li className="flex flex-col p-3">
      <span className="font-medium">{entry.folder}</span>
      <span className="text-muted-foreground">
        <Trans>Cannot be imported: {reason}</Trans>
      </span>
    </li>
  );
}

/** Why the server refused the import, with its own words. */
function ImportProblem({
  failed,
  response,
}: {
  failed: boolean;
  response: importFromContentFolderResponse | undefined;
}) {
  if (failed) {
    return (
      <Problem>
        <Trans>Importing failed. Reload the page and try again.</Trans>
      </Problem>
    );
  }
  if (response === undefined || response.status === 201) {
    return null;
  }
  const reason =
    response.status === 404 || response.status === 409 || response.status === 422
      ? response.data.reason
      : "";
  const advice =
    response.status === 409 ? (
      <Trans>This exam is in the bank already. Delete it first to import it again.</Trans>
    ) : response.status === 404 ? (
      <Trans>The folder is gone. Reload the page.</Trans>
    ) : response.status === 422 ? (
      <Trans>The exam cannot be imported. Fix its file and try again.</Trans>
    ) : (
      <Trans>Importing failed. Reload the page and try again.</Trans>
    );
  return (
    <Problem>
      <span className="flex flex-col gap-1">
        {advice}
        {reason === "" ? null : <span className="text-muted-foreground">{reason}</span>}
      </span>
    </Problem>
  );
}
