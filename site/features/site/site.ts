import type { Locale } from "@/features/i18n/words";

export const REPOSITORY = "https://github.com/redstone-md/letter";

/** The same path as base_path in volt.toml. */
export const BASE_PATH = "/letter";
export const ORIGIN = "https://redstone-md.github.io";

const DOCS = `${REPOSITORY}/blob/main`;

/** Pages of the documentation, in the language of the reader where there is one. */
export const LINKS = {
  issues: `${REPOSITORY}/issues`,
  releases: `${REPOSITORY}/releases`,
  licence: `${DOCS}/LICENSE`,
  install: `${DOCS}/docs/install.md`,
  docs: { en: `${DOCS}/docs/README.md`, ru: `${DOCS}/docs/README.ru.md` },
  privacy: { en: `${DOCS}/README.md#privacy`, ru: `${DOCS}/README.ru.md#приватность` },
  dryRun: { en: `${DOCS}/README.md#dry-run`, ru: `${DOCS}/README.ru.md#пробный-прогон` },
} as const;

/** Address of a file in public/ for plain img, source and fetch: volt adds the base path only to its own components. */
export function asset(path: string): string {
  return `${BASE_PATH}/${path}`;
}

/** Address of the start page in a language. */
export function home(locale: Locale): string {
  return locale === "ru" ? `${BASE_PATH}/ru/` : `${BASE_PATH}/`;
}
