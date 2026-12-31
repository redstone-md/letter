import { useLocale } from "volt-rs/navigation";
import declaredEn from "./en/declared.json";
import downloadEn from "./en/download.json";
import evidenceEn from "./en/evidence.json";
import placesEn from "./en/places.json";
import privacyEn from "./en/privacy.json";
import programEn from "./en/program.json";
import siteEn from "./en/site.json";
import storyEn from "./en/story.json";
import declaredRu from "./ru/declared.json";
import downloadRu from "./ru/download.json";
import evidenceRu from "./ru/evidence.json";
import placesRu from "./ru/places.json";
import privacyRu from "./ru/privacy.json";
import programRu from "./ru/program.json";
import siteRu from "./ru/site.json";
import storyRu from "./ru/story.json";

const en = {
  declared: declaredEn,
  download: downloadEn,
  evidence: evidenceEn,
  places: placesEn,
  privacy: privacyEn,
  program: programEn,
  site: siteEn,
  story: storyEn,
};

export type Dictionary = typeof en;
export type Locale = "en" | "ru";

/** English gives the shape: a text that is missing in Russian is a type error. */
const ru: Dictionary = {
  declared: declaredRu,
  download: downloadRu,
  evidence: evidenceRu,
  places: placesRu,
  privacy: privacyRu,
  program: programRu,
  site: siteRu,
  story: storyRu,
};

export function toLocale(value: string): Locale {
  return value === "ru" ? "ru" : "en";
}

/** For metadata, where hooks do not work. */
export function wordsOf(locale: Locale): Dictionary {
  return locale === "ru" ? ru : en;
}

export function useWords(): Dictionary {
  return wordsOf(toLocale(useLocale()));
}
