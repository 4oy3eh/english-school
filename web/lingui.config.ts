import { defineConfig } from "@lingui/cli";
import { formatter } from "@lingui/format-po";
import { createSwcExtractor } from "@lingui/native-tools";

// Interface languages (docs/DESIGN.md): English is the source text in the
// code; Ukrainian and Russian are translated in the PO catalogs.
export default defineConfig({
  sourceLocale: "en",
  locales: ["en", "uk", "ru"],
  catalogs: [{ path: "<rootDir>/src/locales/{locale}", include: ["<rootDir>/src"] }],
  // The SWC extractor of @lingui/native-tools, so no Babel config is needed.
  extractors: [createSwcExtractor()],
  // Origins without line numbers: moving a line would otherwise change
  // every catalog and fail the sync check (mise task i18n-sync).
  format: formatter({ lineNumbers: false }),
});
