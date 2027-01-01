import type { Locale } from "@/features/i18n/words";

export const REPOSITORY = "https://github.com/redstone-md/letter";

/** The same path as base_path in volt.toml: empty at the root of the domain. */
export const BASE_PATH = "";
export const ORIGIN = "https://letter.but.red";

const DOCS = `${REPOSITORY}/blob/main`;

/** Pages of the documentation, in the language of the reader where there is one. */
export const LINKS = {
  issues: `${REPOSITORY}/issues`,
  releases: `${REPOSITORY}/releases`,
  licence: `${DOCS}/LICENSE`,
  install: `${DOCS}/docs/install.md`,
  docs: { en: `${DOCS}/docs/README.md`, ru: `${DOCS}/docs/README.ru.md` },
  dryRun: { en: `${DOCS}/README.md#dry-run`, ru: `${DOCS}/README.ru.md#пробный-прогон` },
} as const;

/** Address of a file in public/ for plain img, source and fetch: volt adds the base path only to its own components. */
export function asset(path: string): string {
  return `${BASE_PATH}/${path}`;
}

/** The pages of the site, by the end of their address. */
export type PagePath = "" | "privacy/";

/** Address of a page in a language, the start page without a name. */
export function home(locale: Locale, page: PagePath = ""): string {
  return `${BASE_PATH}/${locale === "ru" ? "ru/" : ""}${page}`;
}
