import { useWords } from "@/features/i18n/words";
import styles from "./privacy.module.css";

/** Google asks that the page of a program which reads Gmail names and links this policy. */
const GOOGLE_POLICY = "https://developers.google.com/terms/api-services-user-data-policy";

export function Privacy() {
  const { privacy } = useWords();
  return (
    <main className={styles.page}>
      <article className={styles.letter}>
        <h1>{privacy.title}</h1>
        <p className={styles.date}>{privacy.date}</p>
        <p className={styles.lead}>{privacy.lead}</p>
        {privacy.sections.map(({ id, title, text, rows, link }) => (
          <section key={id} id={id}>
            <h2>{title}</h2>
            {text.map((paragraph) => {
              const [before, after] = paragraph.split("[link]");
              return (
                <p key={before}>
                  {before}
                  {after !== undefined && <a href={GOOGLE_POLICY}>{link}</a>}
                  {after}
                </p>
              );
            })}
            {rows.length > 0 && (
              <dl>
                {rows.map((row) => (
                  <div key={row.name}>
                    <dt>{row.name}</dt>
                    <dd>{row.text}</dd>
                  </div>
                ))}
              </dl>
            )}
          </section>
        ))}
      </article>
    </main>
  );
}
