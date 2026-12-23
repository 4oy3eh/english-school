import { Trans } from "@lingui/react/macro";
import { SettingsTabs } from "../settings/SettingsTabs.tsx";
import { ContentFolderForm } from "../settings/ContentFolderForm.tsx";

/**
 * The teacher's "Settings" section, its "Content" page: the content folder
 * the bank imports exams from.
 */
export function ContentSettingsPage() {
  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-3">
        <h1 className="text-2xl font-semibold">
          <Trans>Settings</Trans>
        </h1>
        <SettingsTabs current="content" />
      </div>
      <section aria-labelledby="content-folder-heading" className="flex flex-col gap-4">
        <div className="flex flex-col gap-1">
          <h2 id="content-folder-heading" className="text-xl font-semibold">
            <Trans>Content folder</Trans>
          </h2>
          <p className="text-muted-foreground">
            <Trans>
              The bank imports exams from the exams folder inside it: one folder per exam, with its
              .json file and its assets folder. It is a folder on the computer the app runs on.
            </Trans>
          </p>
        </div>
        <ContentFolderForm />
      </section>
    </div>
  );
}
