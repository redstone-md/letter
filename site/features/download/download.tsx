import { Rich } from "@/features/i18n/rich";
import { useWords } from "@/features/i18n/words";
import { FILES, RELEASE_PAGE, SYSTEMS } from "@/features/release/release";
import { LINKS } from "@/features/site/site";
import styles from "./download.module.css";
import { takeFile, useTakenFile } from "./taken";

/** Section 6: one ticket for each system, with its files and what to press after the download. */
export function Download() {
  const { download: words } = useWords();
  const taken = useTakenFile();
  return (
    <section id="download" className="section">
      <h2>{words.title}</h2>
      <p>{words.text}</p>
      {SYSTEMS.map(({ id, files }) => {
        const { name, needs, steps } = words.systems[id];
        return (
          <article key={id} id={id} className={styles.ticket}>
            <h3>{name}</h3>
            <p>{needs}</p>
            {files.map((file) => (
              <a key={file} href={FILES[file]} onClick={() => takeFile(file)}>
                {taken === file ? words.again : words.get}: {words.files[file].name}
              </a>
            ))}
            <ol>
              {steps.map((step) => (
                <li key={step.id}>
                  <Rich text={step.text} />
                </li>
              ))}
            </ol>
          </article>
        );
      })}
      <p>
        {words.why} <a href={RELEASE_PAGE}>{words.checksums}</a>. <a href={LINKS.install}>{words.help}</a>.
      </p>
    </section>
  );
}
