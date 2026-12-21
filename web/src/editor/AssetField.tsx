import { Trans, useLingui } from "@lingui/react/macro";
import { Plus, Upload, X } from "lucide-react";
import type { ReactNode } from "react";
import { PickButton } from "@/components/PickButton";
import { SelectField } from "@/components/SelectField";
import { Problem } from "@/components/states/Problem";
import { Button } from "@/components/ui/button";
import { type FileKind, useListFiles } from "../api/generated/api.ts";
import { replaced, without } from "./templates.ts";
import { ACCEPT, type UploadState, useUpload } from "./useUpload.ts";

/** The value of the select for "no file". */
const NONE = "";

/** The exam's files of `kind`, by name; empty while they load. */
function useFileNames(examId: number, kind: FileKind): string[] {
  const files = useListFiles(examId);
  const list = files.data?.status === 200 ? files.data.data : [];
  return list.filter((file) => file.kind === kind).map((file) => file.name);
}

/**
 * Uploads a new picture or recording into the exam; `onStored` gets the
 * name it was stored under. A file over 50 MB is refused before it is
 * sent; the server's refusal shows here.
 */
function UploadFile({
  examId,
  kind,
  onStored,
}: {
  examId: number;
  kind: FileKind;
  onStored: (name: string) => void;
}) {
  const upload = useUpload(examId, onStored);
  return (
    <div className="flex flex-col gap-2">
      <div>
        <PickButton
          icon={<Upload aria-hidden />}
          label={
            upload.state.step === "sending" ? (
              <Trans>Uploading…</Trans>
            ) : kind === "picture" ? (
              <Trans>Upload a picture…</Trans>
            ) : (
              <Trans>Upload a recording…</Trans>
            )
          }
          accept={ACCEPT[kind]}
          onPick={(chosen) => chosen[0] && void upload.send(chosen[0])}
        />
      </div>
      <UploadProblem state={upload.state} />
    </div>
  );
}

/** Why the last upload did not happen. */
function UploadProblem({ state }: { state: UploadState }) {
  switch (state.step) {
    case "large":
      return (
        <Problem>
          <Trans>The file is over 50 MB. Choose a smaller one.</Trans>
        </Problem>
      );
    case "refused":
      return (
        <Problem>
          <Trans>The file was not uploaded.</Trans> {state.reason}
        </Problem>
      );
    default:
      return null;
  }
}

/**
 * One file of the exam, chosen by name from its files of `kind`, or a new
 * one uploaded. `optional` offers "None". A name the exam has no file for
 * stays shown, marked missing (the server lists it among the problems).
 */
export function AssetField({
  examId,
  id,
  label,
  kind,
  value,
  onChange,
  optional = false,
}: {
  examId: number;
  id: string;
  label: ReactNode;
  kind: FileKind;
  value: string | null | undefined;
  onChange: (name: string | null) => void;
  optional?: boolean;
}) {
  const { t } = useLingui();
  const names = useFileNames(examId, kind);
  const current = value ?? NONE;
  const items: Record<string, string> = {};
  if (optional || current === NONE) {
    items[NONE] = optional ? t`None` : t`Choose a file`;
  }
  for (const name of names) {
    items[name] = name;
  }
  if (current !== NONE && !names.includes(current)) {
    items[current] = t`${current} (missing)`;
  }
  return (
    <div className="flex flex-wrap items-end gap-3">
      <SelectField
        id={id}
        label={label}
        items={items}
        value={current}
        onPick={(name) => onChange(name === NONE ? null : name)}
        className="min-w-48"
      />
      <UploadFile examId={examId} kind={kind} onStored={onChange} />
    </div>
  );
}

/** A list of the exam's pictures, such as those shown with a passage. */
export function PictureList({
  examId,
  id,
  label,
  values,
  onChange,
}: {
  examId: number;
  id: string;
  label: ReactNode;
  values: readonly string[];
  onChange: (values: string[]) => void;
}) {
  const { t } = useLingui();
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-2 text-sm font-medium">{label}</legend>
      {values.map((value, index) => {
        const number = index + 1;
        return (
          // Entries have no id of their own: the position is their key.
          <div key={index} className="flex items-end gap-2">
            <AssetField
              examId={examId}
              id={`${id}-${index}`}
              label={<Trans>Picture {number}</Trans>}
              kind="picture"
              value={value}
              onChange={(name) => onChange(replaced(values, index, name ?? ""))}
            />
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label={t`Remove picture ${number}`}
              onClick={() => onChange(without(values, index))}
            >
              <X aria-hidden />
            </Button>
          </div>
        );
      })}
      <div>
        <Button type="button" variant="outline" onClick={() => onChange([...values, ""])}>
          <Plus aria-hidden />
          <Trans>Add a picture</Trans>
        </Button>
      </div>
    </fieldset>
  );
}
