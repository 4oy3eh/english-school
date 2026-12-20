import { Plural, Trans, useLingui } from "@lingui/react/macro";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { FileJson, FolderOpen, Images, Upload } from "lucide-react";
import { type ChangeEvent, type ReactNode, useRef, useState } from "react";
import { Problem } from "@/components/states/Problem";
import { Button, buttonVariants } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  type ImportedExam,
  getListExamsQueryKey,
  type importUploadResponse,
  useImportUpload,
} from "../api/generated/api.ts";
import { checkSizes, isZip, mergeAssets, sizeText } from "./importFiles.ts";

/** The button that opens the import, and the import dialog. */
export function ImportButton() {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger className={buttonVariants()}>
        <Upload aria-hidden />
        <Trans>Import an exam</Trans>
      </DialogTrigger>
      <DialogContent showCloseButton={false} className="sm:max-w-lg">
        <ImportForm onClose={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  );
}

/**
 * The exam file and its pictures and recordings, checked against the size
 * limits, then sent; a draft without unused files opens in the preview.
 */
function ImportForm({ onClose }: { onClose: () => void }) {
  const [exam, setExam] = useState<File | null>(null);
  const [files, setFiles] = useState<File[]>([]);
  const [folder, setFolder] = useState<File[]>([]);
  const [imported, setImported] = useState<ImportedExam | null>(null);
  const openPreview = useOpenPreview();
  const upload = useUpload(openPreview, setImported);
  if (imported !== null) {
    return <Imported imported={imported} onClose={onClose} onOpen={openPreview} />;
  }
  const assets = mergeAssets(files, folder);
  const sizes = checkSizes(exam, assets);
  const zipped = exam !== null && isZip(exam);
  const sendable = exam !== null && !zipped && sizes.tooLarge.length === 0 && !sizes.overTotal;
  return (
    <>
      <ImportHeader />
      <ExamFilePicker exam={exam} onPick={(file) => (upload.reset(), setExam(file))} />
      <AssetPickers
        assets={assets}
        total={sizes.total - (exam?.size ?? 0)}
        onFiles={(chosen) => (upload.reset(), setFiles(chosen))}
        onFolder={(chosen) => (upload.reset(), setFolder(chosen))}
      />
      <FileProblem zipped={zipped} tooLarge={sizes.tooLarge} overTotal={sizes.overTotal} />
      <UploadProblem failed={upload.isError} response={upload.data} />
      <DialogFooter>
        <DialogClose className={buttonVariants({ variant: "outline" })}>
          <Trans>Close</Trans>
        </DialogClose>
        <Button
          type="button"
          disabled={!sendable || upload.isPending}
          onClick={() => exam && upload.mutate({ data: { exam, assets } })}
        >
          {upload.isPending ? <Trans>Importing…</Trans> : <Trans>Import the exam</Trans>}
        </Button>
      </DialogFooter>
    </>
  );
}

/**
 * The upload: after a success the bank is read again, and the preview
 * opens unless some chosen files were not used (`onUnused` shows them).
 */
function useUpload(
  openPreview: (id: number) => Promise<void>,
  onUnused: (imported: ImportedExam) => void,
) {
  const queryClient = useQueryClient();
  return useImportUpload({
    mutation: {
      onSuccess: async (response) => {
        if (response.status !== 201) {
          return;
        }
        await queryClient.invalidateQueries({ queryKey: getListExamsQueryKey() });
        if (response.data.unused.length === 0) {
          await openPreview(response.data.id);
        } else {
          onUnused(response.data);
        }
      },
    },
  });
}

/** Opens the preview of exam `id`. */
function useOpenPreview() {
  const navigate = useNavigate();
  return (id: number) => navigate({ to: "/teacher/exams/$examId", params: { examId: String(id) } });
}

/** The title and what the import needs. */
function ImportHeader() {
  return (
    <DialogHeader>
      <DialogTitle>
        <Trans>Import an exam</Trans>
      </DialogTitle>
      <DialogDescription>
        <Trans>
          Choose the exam file (.json) and the pictures and recordings it uses, each up to 50 MB,
          300 MB in all. An export (.zip) is unpacked first. The exam comes in as a draft: preview
          it before you publish it.
        </Trans>
      </DialogDescription>
    </DialogHeader>
  );
}

/**
 * A button that opens the browser's file chooser, which stays hidden: its
 * words follow the browser's language, not the app's.
 */
function PickButton({
  icon,
  label,
  accept,
  multiple = false,
  folder = false,
  onPick,
}: {
  icon: ReactNode;
  label: ReactNode;
  accept?: string;
  multiple?: boolean;
  folder?: boolean;
  onPick: (files: File[]) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const pick = (event: ChangeEvent<HTMLInputElement>) => {
    onPick([...(event.target.files ?? [])]);
    // Cleared, so the same files can be chosen again after a fix.
    event.target.value = "";
  };
  return (
    <>
      <Button type="button" variant="outline" onClick={() => input.current?.click()}>
        {icon}
        {label}
      </Button>
      <Input
        ref={(element) => {
          input.current = element;
          if (element !== null) {
            element.webkitdirectory = folder;
          }
        }}
        type="file"
        className="hidden"
        accept={accept}
        multiple={multiple}
        onChange={pick}
      />
    </>
  );
}

/** The chooser of the exam file and the chosen file's name. */
function ExamFilePicker({ exam, onPick }: { exam: File | null; onPick: (file: File) => void }) {
  const name = exam?.name;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <PickButton
        icon={<FileJson aria-hidden />}
        label={<Trans>Choose the exam file…</Trans>}
        accept=".json,application/json"
        onPick={(chosen) => chosen[0] && onPick(chosen[0])}
      />
      <span className="text-muted-foreground" aria-live="polite">
        {name === undefined ? <Trans>No exam file chosen</Trans> : name}
      </span>
    </div>
  );
}

/** The choosers of single files and of a folder, and what was chosen. */
function AssetPickers({
  assets,
  total,
  onFiles,
  onFolder,
}: {
  assets: File[];
  total: number;
  onFiles: (files: File[]) => void;
  onFolder: (files: File[]) => void;
}) {
  const { i18n } = useLingui();
  const size = sizeText(total, i18n.locale);
  const count = assets.length;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        <PickButton
          icon={<Images aria-hidden />}
          label={<Trans>Choose pictures and recordings…</Trans>}
          accept="image/*,audio/*"
          multiple
          onPick={onFiles}
        />
        <PickButton
          icon={<FolderOpen aria-hidden />}
          label={<Trans>Choose a folder…</Trans>}
          folder
          onPick={onFolder}
        />
      </div>
      <p className="text-muted-foreground" aria-live="polite">
        <Plural
          value={count}
          one={`# file chosen, ${size} in all`}
          other={`# files chosen, ${size} in all`}
        />
      </p>
    </div>
  );
}

/** What is wrong with the chosen files, before anything is sent. */
function FileProblem({
  zipped,
  tooLarge,
  overTotal,
}: {
  zipped: boolean;
  tooLarge: string[];
  overTotal: boolean;
}) {
  const names = tooLarge.join(", ");
  if (zipped) {
    return (
      <Problem>
        <Trans>
          This is a .zip. Unpack it first, then choose the .json file inside and its assets folder.
        </Trans>
      </Problem>
    );
  }
  if (tooLarge.length > 0) {
    return (
      <Problem>
        <Trans>Over 50 MB: {names}. Make these files smaller or leave them out.</Trans>
      </Problem>
    );
  }
  if (overTotal) {
    return (
      <Problem>
        <Trans>The files take over 300 MB together. Choose only the ones this exam uses.</Trans>
      </Problem>
    );
  }
  return null;
}

/** Why the server refused the import, with its own words for the file. */
function UploadProblem({
  failed,
  response,
}: {
  failed: boolean;
  response: importUploadResponse | undefined;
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
    response.status === 409 || response.status === 413 || response.status === 422
      ? response.data.reason
      : "";
  const advice =
    response.status === 409 ? (
      <Trans>This exam is in the bank already. Delete it first to import it again.</Trans>
    ) : response.status === 413 ? (
      <Trans>A file is too large.</Trans>
    ) : response.status === 422 ? (
      <Trans>The exam cannot be imported. Fix the file and try again.</Trans>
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

/** The draft is in, but some chosen files were not used by it. */
function Imported({
  imported,
  onClose,
  onOpen,
}: {
  imported: ImportedExam;
  onClose: () => void;
  onOpen: (id: number) => Promise<void>;
}) {
  const count = imported.unused.length;
  return (
    <>
      <DialogHeader>
        <DialogTitle>
          <Trans>The exam is in the bank as a draft</Trans>
        </DialogTitle>
        <DialogDescription>
          <Plural
            value={count}
            one="# chosen file is not used by the exam and was left out:"
            other="# chosen files are not used by the exam and were left out:"
          />
        </DialogDescription>
      </DialogHeader>
      <ul className="max-h-40 overflow-y-auto rounded-lg border p-2 text-muted-foreground">
        {imported.unused.map((name) => (
          <li key={name}>{name}</li>
        ))}
      </ul>
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          <Trans>Back to the bank</Trans>
        </Button>
        <Button type="button" onClick={() => void onOpen(imported.id)}>
          <Trans>Open the preview</Trans>
        </Button>
      </DialogFooter>
    </>
  );
}
