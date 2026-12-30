import { useWords } from "@/features/i18n/words";
import { RELEASE_PAGE, SYSTEMS } from "@/features/release/release";
import { LINKS } from "@/features/site/site";
import styles from "./download.module.css";
import { SendLink } from "./send-link";
import { Ticket } from "./ticket";

/** Section 6: one ticket for each system, with its files and what to press after the download. */
export function Download() {
  const { download: words } = useWords();
  const { phone } = words.button;
  return (
    <section id="download" className={`section ${styles.download}`}>
      <div className={styles.head}>
        <h2>{words.title}</h2>
        <p>{words.text}</p>
      </div>
      <p className={styles.phone}>
        {phone.note}. <SendLink className={styles.send}>{phone.name}</SendLink>
      </p>
      <div className={styles.tickets}>
        {SYSTEMS.map((system) => (
          <Ticket key={system.id} {...system} />
        ))}
      </div>
      <p className={styles.after}>
        {words.why} <a href={RELEASE_PAGE}>{words.checksums}</a>. <a href={LINKS.install}>{words.help}</a>.
      </p>
    </section>
  );
}
