import { useLingui } from "@lingui/react/macro";
import type { ReportedSkill, Skill, Stimulus } from "../api/generated/api.ts";
import type { AddableType } from "./templates.ts";

/**
 * The words for each stimulus kind, item type and skill the editor offers;
 * a kind's name fits the narrow section column in every language.
 */
export function useEditorNames() {
  const { t } = useLingui();
  const stimulus: Record<Stimulus["kind"], string> = {
    passage_text: t`Text or questions`,
    gapped_text: t`Text with gaps`,
    audio_asset: t`Recording`,
    image_set: t`Pictures`,
    matching_pool: t`Options A, B, C…`,
  };
  const itemType: Record<AddableType, string> = {
    single_choice: t`Choose one option`,
    gap_fill: t`Fill the gap`,
    matching: t`Match an option`,
    key_word_transformation: t`Key word transformation`,
    open_writing: t`Writing`,
    colour_task: t`Colour the picture`,
    mark_toggle: t`Mark the row`,
  };
  const skill: Record<Skill, string> = {
    reading: t`Reading`,
    listening: t`Listening`,
    writing: t`Writing`,
  };
  const reported: Record<ReportedSkill, string> = {
    reading: t`Reading`,
    use_of_english: t`Use of English`,
    listening: t`Listening`,
    writing: t`Writing`,
  };
  return { stimulus, itemType, skill, reported };
}
