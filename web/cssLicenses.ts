import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Plugin } from "vite";

/** One package's notice, in the format Vite's own list uses. */
function notice(packageDir: string): string {
  const manifest = JSON.parse(readFileSync(join(packageDir, "package.json"), "utf-8")) as {
    name: string;
    version: string;
    license: string;
  };
  const licenseFile = readdirSync(packageDir).find((file) => /^licen[cs]e/i.test(file));
  if (licenseFile === undefined) {
    throw new Error(`${manifest.name} has no LICENSE file in ${packageDir}`);
  }
  const text = readFileSync(join(packageDir, licenseFile), "utf-8").trim();
  return `\n## ${manifest.name} - ${manifest.version} (${manifest.license})\n\n${text}\n`;
}

/**
 * Adds the notices of packages that reach the app only through CSS
 * `@import` to the licence file of `build.license`. Vite lists only the
 * packages of the JS bundle, so without this the notices of Tailwind and
 * the like would not ship. Fails the build if that file is missing.
 *
 * @param fileName - the `build.license.fileName` to extend.
 * @param packages - the package names whose notices to add.
 * @returns the Vite plugin.
 */
export function cssLicenses(fileName: string, packages: string[]): Plugin {
  let root = "";
  return {
    name: "css-licenses",
    apply: "build",
    configResolved(config) {
      root = config.root;
    },
    generateBundle: {
      // After Vite's own licence plugin has emitted the file.
      order: "post",
      handler(_options, bundle) {
        const asset = bundle[fileName];
        if (asset?.type !== "asset" || typeof asset.source !== "string") {
          this.error(`${fileName} was not written by build.license`);
        }
        const notices = packages.map((name) => notice(join(root, "node_modules", name)));
        asset.source += notices.join("");
      },
    },
  };
}
