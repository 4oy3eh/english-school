import { Trans } from "@lingui/react/macro";
import type { Work } from "../api/generated/api.ts";
import { SkillName } from "../exam/ExamSection.tsx";

/**
 * The feedback by skill in the printed report: only the text the teacher
 * approved while it holds for the marks; nothing otherwise. The labels are
 * in the interface language, the text in the language it was written in.
 */
export function FeedbackReport({ work }: { work: Work }) {
  const feedback = work.feedback?.approved;
  if (!feedback) {
    return null;
  }
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-xl font-semibold">
        <Trans>Feedback by skill</Trans>
      </h2>
      {feedback.skills.map((skill) => (
        <div key={skill.skill} className="flex flex-col gap-1 break-inside-avoid">
          <h3 className="font-semibold">
            <SkillName skill={skill.skill} />
          </h3>
          <p>
            <span className="font-medium">
              <Trans>What went well:</Trans>
            </span>{" "}
            {skill.strengths}
          </p>
          <p>
            <span className="font-medium">
              <Trans>What to work on:</Trans>
            </span>{" "}
            {skill.weaknesses}
          </p>
        </div>
      ))}
      <p className="break-inside-avoid">
        <span className="font-medium">
          <Trans>Summary:</Trans>
        </span>{" "}
        {feedback.summary}
      </p>
    </section>
  );
}
