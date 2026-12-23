import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useId, useRef, useState } from "react";
import { TextField } from "@/components/TextField";
import { Loading } from "@/components/states/Loading";
import { Problem, ServerProblem, Unreachable } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import {
  type ContentFolder,
  getGetContentFolderQueryKey,
  useGetContentFolder,
  useSetContentFolder,
} from "../api/generated/api.ts";

/**
 * The school's content folder: the folder on the server's computer the
 * bank imports exams from, and whether it holds any.
 */
export function ContentFolderForm() {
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
  return <FolderForm folder={folder.data.data} />;
}

/** The folder's field, "Save", "Use the default" and what it holds. */
function FolderForm({ folder }: { folder: ContentFolder }) {
  const { t } = useLingui();
  const id = useId();
  const [path, setPath] = useState(folder.path);
  const field = useRef<HTMLInputElement>(null);
  const queryClient = useQueryClient();
  const save = useSetContentFolder({
    mutation: {
      onSuccess: async (response) => {
        if (response.status === 200) {
          setPath(response.data.path);
          await queryClient.invalidateQueries({ queryKey: getGetContentFolderQueryKey() });
        }
      },
    },
  });
  const failed = save.isError || (save.data !== undefined && save.data.status !== 200);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    save.mutate({ data: { path } });
  };
  return (
    <form className="flex flex-col gap-3" onSubmit={submit}>
      <TextField
        id={id}
        ref={field}
        label={<Trans>Folder</Trans>}
        value={path}
        onChange={(event) => setPath(event.target.value)}
        spellCheck={false}
        autoComplete="off"
      />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={save.isPending}>
          <Trans>Save</Trans>
        </Button>
        {folder.is_default ? null : (
          <Button
            type="button"
            variant="outline"
            disabled={save.isPending}
            onClick={() =>
              // The button goes away once used: focus moves to the field.
              save.mutate({ data: { path: null } }, { onSuccess: () => field.current?.focus() })
            }
          >
            <Trans>Use the default</Trans>
          </Button>
        )}
      </div>
      <FolderState folder={folder} />
      {failed ? (
        <Problem>{t`The change was not saved. Reload the page and try again.`}</Problem>
      ) : null}
    </form>
  );
}

/** Whether the saved folder holds exams, said again after each change. */
function FolderState({ folder }: { folder: ContentFolder }) {
  const count = folder.exams.length;
  return (
    <p className="text-muted-foreground" aria-live="polite">
      {folder.is_default ? (
        <>
          <Trans>The default: the content repository next to the app.</Trans>{" "}
        </>
      ) : null}
      {folder.found ? (
        <Plural value={count} one="It holds # exam." other="It holds # exams." />
      ) : (
        <Trans>It has no exams folder.</Trans>
      )}
    </p>
  );
}
