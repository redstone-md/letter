import { useLocale } from "volt-rs/navigation";
import { Rich } from "@/features/i18n/rich";
import { toLocale, useWords } from "@/features/i18n/words";
import { LINKS } from "@/features/site/site";
import styles from "./declared.module.css";

/** Section 7: the customs form, the one place for everything Letter cannot do yet. */
export function Declared() {
  const { declared } = useWords();
  const locale = toLocale(useLocale());
  return (
    <section id="declared" className={`section ${styles.declared}`}>
      <div className={styles.form}>
        <div className={styles.head}>
          <h2>{declared.title}</h2>
          <p>
            <Rich text={declared.text} />
          </p>
        </div>
        <dl className={styles.rows}>
          {declared.rows.map(({ name, text }) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>{text}</dd>
            </div>
          ))}
        </dl>
        <p className={styles.dryRun}>
          {declared.dryRun.text} <a href={LINKS.dryRun[locale]}>{declared.dryRun.link}</a>
        </p>
      </div>
    </section>
  );
}
