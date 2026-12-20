// A PO catalog imported from code: the Lingui Vite plugin compiles it.
declare module "*.po" {
  import type { Messages } from "@lingui/core";

  /** The compiled messages of the catalog. */
  export const messages: Messages;
}
