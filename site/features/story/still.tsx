import type { Locale } from "@/features/i18n/words";
import { asset } from "@/features/site/site";
import { NARROW } from "./story-player";

const DARK = "(prefers-color-scheme: dark)";

interface StillProps {
  /** Moment of the story: public/scene/still-<name>-<language>[-dark][-small].webp */
  name: "heap" | "reason" | "order";
  locale: Locale;
  alt: string;
  /** Sizes of the desktop's and the phone's file. */
  wide: [width: number, height: number];
  small: [width: number, height: number];
  /** The first picture of the page: it has its own light for the night and must come at once. */
  first?: boolean;
  className?: string;
}

/** A picture of the stage, drawn by tools/scene/stills.mjs. */
export function Still({ name, locale, alt, wide, small, first = false, className }: StillProps) {
  const file = (look: string) => asset(`scene/still-${name}-${locale}${look}.webp`);
  const [smallWidth, smallHeight] = small;
  return (
    <picture className={className}>
      {first && (
        <source media={`${NARROW} and ${DARK}`} srcSet={file("-dark-small")} width={smallWidth} height={smallHeight} />
      )}
      <source media={NARROW} srcSet={file("-small")} width={smallWidth} height={smallHeight} />
      {first && <source media={DARK} srcSet={file("-dark")} width={wide[0]} height={wide[1]} />}
      <img
        src={file("")}
        alt={alt}
        width={wide[0]}
        height={wide[1]}
        loading={first ? "eager" : "lazy"}
        fetchPriority={first ? "high" : "auto"}
        decoding="async"
      />
    </picture>
  );
}
