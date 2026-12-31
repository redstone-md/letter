import type { ReactNode } from "react";
import type { Dictionary } from "@/features/i18n/words";
import styles from "./beat.module.css";

interface BeatProps {
  title: string;
  text: string;
  /** What the stage shows meanwhile, for the page without motion. */
  still?: ReactNode;
  /** Words of the button that ends the story. */
  download?: string;
  /** What the live stage shows, for a screen reader. */
  spoken?: string;
  children?: ReactNode;
}

/** One caption of the story. */
export function Beat({ title, text, still, download, spoken, children }: BeatProps) {
  return (
    <div className={still ? `${styles.beat} ${styles.framed}` : styles.beat} data-caption>
      {still}
      <div className={styles.words}>
        <h2>{title}</h2>
        <p>{text}</p>
        {download && (
          <a className={styles.get} href="#download">
            {download}
          </a>
        )}
      </div>
      {spoken && <p className={styles.spoken}>{spoken}</p>}
      {children}
    </div>
  );
}

/** The quoted words in a foreign language, with what they mean. */
export function Quotes({ letters }: { letters: Dictionary["story"]["reason"]["letters"] }) {
  return (
    <ul className={styles.quotes}>
      {letters
        .filter(({ meaning }) => meaning)
        .map(({ from, lang, quote, meaning }) => (
          <li key={from}>
            <q lang={lang}>{quote}</q>
            <span>{meaning}</span>
          </li>
        ))}
    </ul>
  );
}
