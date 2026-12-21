import { Trans, useLingui } from "@lingui/react/macro";
import { Plus, X } from "lucide-react";
import { TextField } from "@/components/TextField";
import { Button } from "@/components/ui/button";
import type { PoolOption, Recording, Stimulus } from "../api/generated/api.ts";
import { AssetField, PictureList } from "./AssetField.tsx";
import { CheckField, TextAreaField } from "./fields.tsx";
import { nextKey, poolOption, replaced, without } from "./templates.ts";

/** Props of a stimulus form of one kind. */
interface FormProps<K extends Stimulus["kind"]> {
  /** The exam the files belong to. */
  examId: number;
  /** Start of the fields' ids. */
  id: string;
  /** The stimulus as typed. */
  stimulus: Extract<Stimulus, { kind: K }>;
  /** Called with the changed stimulus. */
  onChange: (stimulus: Extract<Stimulus, { kind: K }>) => void;
}

/** The fields of a section's stimulus, by its kind. */
export function StimulusFields({
  examId,
  id,
  stimulus,
  onChange,
}: {
  examId: number;
  id: string;
  stimulus: Stimulus;
  onChange: (stimulus: Stimulus) => void;
}) {
  switch (stimulus.kind) {
    case "passage_text":
    case "gapped_text":
      return <TextForm examId={examId} id={id} stimulus={stimulus} onChange={onChange} />;
    case "audio_asset":
      return <AudioForm examId={examId} id={id} stimulus={stimulus} onChange={onChange} />;
    case "image_set":
      return (
        <PictureList
          examId={examId}
          id={`${id}-pictures`}
          label={<Trans>Pictures</Trans>}
          values={stimulus.asset_ids}
          onChange={(asset_ids) => onChange({ ...stimulus, asset_ids })}
        />
      );
    case "matching_pool":
      return <PoolForm examId={examId} id={id} stimulus={stimulus} onChange={onChange} />;
  }
}

/** A passage, or a passage with numbered gaps, and its pictures. */
function TextForm({ examId, id, stimulus, onChange }: FormProps<"passage_text" | "gapped_text">) {
  return (
    <>
      <TextAreaField
        id={`${id}-text`}
        label={
          stimulus.kind === "gapped_text" ? (
            <Trans>Text with numbered gaps</Trans>
          ) : (
            <Trans>Text (leave it empty for separate questions)</Trans>
          )
        }
        value={stimulus.text}
        onChange={(text) => onChange({ ...stimulus, text })}
      />
      <PictureList
        examId={examId}
        id={`${id}-images`}
        label={<Trans>Pictures with the text</Trans>}
        values={stimulus.images ?? []}
        onChange={(images) => onChange({ ...stimulus, images })}
      />
    </>
  );
}

/** A recording, the instructions clip before it, and pictures. */
function AudioForm({ examId, id, stimulus, onChange }: FormProps<"audio_asset">) {
  return (
    <>
      <AssetField
        examId={examId}
        id={`${id}-recording`}
        label={<Trans>Recording</Trans>}
        kind="recording"
        value={stimulus.asset_id}
        onChange={(name) => onChange({ ...stimulus, asset_id: name ?? "" })}
      />
      <AssetField
        examId={examId}
        id={`${id}-instructions`}
        label={<Trans>Instructions clip before it</Trans>}
        kind="recording"
        optional
        value={stimulus.preview_asset_id}
        onChange={(name) => onChange({ ...stimulus, preview_asset_id: name })}
      />
      <PictureList
        examId={examId}
        id={`${id}-images`}
        label={<Trans>Pictures with the recording</Trans>}
        values={stimulus.images ?? []}
        onChange={(images) => onChange({ ...stimulus, images })}
      />
    </>
  );
}

/** The options of a matching pool, its text, recording and pictures. */
function PoolForm({ examId, id, stimulus, onChange }: FormProps<"matching_pool">) {
  const audio = stimulus.audio;
  const setAudio = (next: Recording | null) => onChange({ ...stimulus, audio: next });
  return (
    <>
      <TextAreaField
        id={`${id}-text`}
        label={<Trans>Text above the options</Trans>}
        value={stimulus.text ?? ""}
        onChange={(text) => onChange({ ...stimulus, text })}
      />
      <PoolOptions
        examId={examId}
        id={`${id}-options`}
        options={stimulus.options}
        onChange={(options) => onChange({ ...stimulus, options })}
      />
      <CheckField
        id={`${id}-once`}
        label={<Trans>Each option fits one question at most</Trans>}
        checked={stimulus.each_option_once}
        onChange={(each_option_once) => onChange({ ...stimulus, each_option_once })}
      />
      <AssetField
        examId={examId}
        id={`${id}-recording`}
        label={<Trans>Recording of this part</Trans>}
        kind="recording"
        optional
        value={audio?.asset_id}
        onChange={(name) => setAudio(name === null ? null : { ...audio, asset_id: name })}
      />
      {audio ? (
        <AssetField
          examId={examId}
          id={`${id}-instructions`}
          label={<Trans>Instructions clip before it</Trans>}
          kind="recording"
          optional
          value={audio.preview_asset_id}
          onChange={(name) => setAudio({ ...audio, preview_asset_id: name })}
        />
      ) : null}
      <PictureList
        examId={examId}
        id={`${id}-images`}
        label={<Trans>Pictures above the options</Trans>}
        values={stimulus.images ?? []}
        onChange={(images) => onChange({ ...stimulus, images })}
      />
    </>
  );
}

/** The lettered options of a pool: a text each and an optional picture. */
function PoolOptions({
  examId,
  id,
  options,
  onChange,
}: {
  examId: number;
  id: string;
  options: PoolOption[];
  onChange: (options: PoolOption[]) => void;
}) {
  const { t } = useLingui();
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-2 text-sm font-medium">
        <Trans>Options</Trans>
      </legend>
      {options.map((option, index) => {
        const key = option.key;
        const change = (patch: Partial<PoolOption>) =>
          onChange(replaced(options, index, { ...option, ...patch }));
        return (
          <div key={key} className="flex flex-wrap items-end gap-3 border-b pb-3">
            <TextField
              id={`${id}-${key}`}
              label={<Trans>Option {key}</Trans>}
              className="min-w-48 flex-1"
              value={option.text}
              onChange={(event) => change({ text: event.target.value })}
            />
            <AssetField
              examId={examId}
              id={`${id}-${key}-image`}
              label={<Trans>Picture of option {key}</Trans>}
              kind="picture"
              optional
              value={option.image}
              onChange={(image) => change({ image })}
            />
            <Button
              type="button"
              variant="ghost"
              size="icon"
              aria-label={t`Remove option ${key}`}
              onClick={() => onChange(without(options, index))}
            >
              <X aria-hidden />
            </Button>
          </div>
        );
      })}
      <div>
        <Button
          type="button"
          variant="outline"
          onClick={() => onChange([...options, poolOption(nextKey(options))])}
        >
          <Plus aria-hidden />
          <Trans>Add an option</Trans>
        </Button>
      </div>
    </fieldset>
  );
}
