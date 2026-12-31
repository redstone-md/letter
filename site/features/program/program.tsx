import { type KeyboardEvent, useRef, useState } from "react";
import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import { Shot, type ShotName } from "@/features/shot/shot";
import { ZoomShot } from "@/features/shot/zoom-shot";
import { home } from "@/features/site/site";
import styles from "./program.module.css";

const STEPS: Record<string, number> = { ArrowRight: 1, ArrowLeft: -1 };

/** Section 5: the mail program of every day, and where the mail stays. Without a script all views stand open. */
export function Program() {
  const { program } = useWords();
  const { views, privacy } = program;
  const locale = toLocale(useLocale());
  const [shown, setShown] = useState(0);
  const tabs = useRef<HTMLDivElement>(null);

  const move = (event: KeyboardEvent) => {
    const step = STEPS[event.key];
    const ends = { Home: 0, End: views.length - 1 }[event.key];
    const next = step ? (shown + step + views.length) % views.length : ends;
    if (next === undefined) return;
    event.preventDefault();
    setShown(next);
    tabs.current?.querySelectorAll<HTMLElement>("[role=tab]")[next]?.focus();
  };

  return (
    <section id="program" className={`section ${styles.program}`}>
      <h2>{program.title}</h2>
      <div ref={tabs} className={styles.tabs} role="tablist" aria-label={program.title}>
        {views.map(({ id, name }, index) => (
          <button
            key={id}
            type="button"
            role="tab"
            id={`tab-${id}`}
            aria-controls={`view-${id}`}
            aria-selected={shown === index}
            tabIndex={shown === index ? 0 : -1}
            onClick={() => setShown(index)}
            onKeyDown={move}
          >
            {name}
          </button>
        ))}
      </div>
      <div className={styles.folder}>
        {views.map(({ id, name, text, alt }, index) => (
          <div
            key={id}
            className={styles.view}
            role="tabpanel"
            id={`view-${id}`}
            aria-labelledby={`tab-${id}`}
            data-shown={shown === index || undefined}
          >
            <div className={styles.words}>
              <h3>{name}</h3>
              <p>{text}</p>
            </div>
            <ZoomShot name={id as ShotName} alt={alt}>
              <Shot className={styles.whole} name={id as ShotName} alt={alt} sizes="(min-width: 64rem) 72vw, 92vw" />
              <Shot className={styles.part} name={`${id}-part` as ShotName} alt={alt} sizes="92vw" />
            </ZoomShot>
          </div>
        ))}
      </div>
      <div className={styles.privacy}>
        <h3>{privacy.title}</h3>
        <p>
          {privacy.text} <a href={home(locale, "privacy/")}>{privacy.link}</a>
        </p>
      </div>
    </section>
  );
}
