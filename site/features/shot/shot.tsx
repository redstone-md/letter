import { useLocale } from "volt-rs/navigation";
import { type Locale, toLocale } from "@/features/i18n/words";
import { asset } from "@/features/site/site";
import shots from "./shots.json";
import sizes from "./sizes.json";

export type ShotName = keyof typeof shots;

interface ShotProps {
  name: ShotName;
  alt: string;
  /** How wide the picture stands on the page, as in the sizes attribute of img. */
  sizes: string;
  className?: string;
}

/** One file of a picture, by default the largest. */
export function shotAddress(name: ShotName, theme: string, locale: Locale, size = Math.max(...shots[name].widths)) {
  return asset(`shots/${name}-${theme}-${locale}-${size}.webp`);
}

/** A real screenshot of the program in the language and the theme of the reader. */
export function Shot({ name, alt, sizes: shown, className }: ShotProps) {
  const locale = toLocale(useLocale());
  const { widths } = shots[name];
  const [width, height] = sizes[name];
  const address = (theme: string, size: number) => shotAddress(name, theme, locale, size);
  const set = (theme: string) => widths.map((size) => `${address(theme, size)} ${size}w`).join(", ");
  return (
    <picture>
      <source media="(prefers-color-scheme: dark)" srcSet={set("dark")} sizes={shown} />
      <img
        className={className}
        src={address("light", Math.min(...widths))}
        srcSet={set("light")}
        sizes={shown}
        width={width}
        height={height}
        alt={alt}
        loading="lazy"
        decoding="async"
      />
    </picture>
  );
}
