import { useRef } from "react";
import { useWords } from "@/features/i18n/words";
import { useEntrance } from "@/features/motion/use-entrance";
import styles from "./places.module.css";

/** Section 4: the rack with one shelf for each place a message can go to. */
export function Places() {
  const { places } = useWords();
  const rack = useRef<HTMLUListElement>(null);
  useEntrance(rack);
  return (
    <section id="places" className={`section ${styles.places}`}>
      <div className={styles.head}>
        <h2>{places.title}</h2>
        <p>{places.text}</p>
      </div>
      <ul ref={rack} className={styles.rack}>
        {places.places.map(({ id, name, text, example }) => (
          <li key={id} className={styles.shelf} data-place={id}>
            <h3>{name}</h3>
            <p>{text}</p>
            <div className={styles.mail}>
              <span className={styles.sheet} aria-hidden="true" />
              <span className={styles.sheet} aria-hidden="true" />
              {example && (
                <div className={styles.letter}>
                  {id === "needs-me" && <span className={styles.flag}>{example.note}</span>}
                  <b>{example.from}</b>
                  <span lang="en">{example.subject}</span>
                </div>
              )}
            </div>
            {id === "unclear" && <p className={styles.note}>{example?.note}</p>}
          </li>
        ))}
      </ul>
    </section>
  );
}
