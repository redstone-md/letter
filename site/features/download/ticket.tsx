import { useRef } from "react";
import { Rich } from "@/features/i18n/rich";
import { useWords } from "@/features/i18n/words";
import { useEntrance } from "@/features/motion/use-entrance";
import type { SYSTEMS } from "@/features/release/release";
import { LINKS } from "@/features/site/site";
import cut from "./cut.module.css";
import { Fold } from "./fold";
import { Postmark } from "./postmark";
import { Steps } from "./steps";
import { Stub } from "./stub";
import { useTakenFile } from "./taken";
import styles from "./ticket.module.css";
import { WhichMac } from "./which-mac";

/** One system: its files are the stubs, and the ticket says what to press after the download. */
export function Ticket({ id, files }: (typeof SYSTEMS)[number]) {
  const { download: words } = useWords();
  const { name, needs, steps, besides } = words.systems[id];
  const taken = useTakenFile();
  const here = taken !== null && files.includes(taken);
  const ticket = useRef<HTMLElement>(null);
  useEntrance(ticket);
  return (
    <article ref={ticket} id={id} className={styles.ticket} data-ticket={id}>
      <div className={styles.body}>
        <div className={`${styles.paper} ${cut.corners}`}>
          <header className={styles.head}>
            <div>
              <h3>{name}</h3>
              <p>{needs}</p>
              <p className={styles.yours}>{words.yours}</p>
            </div>
            <Postmark className={styles.postmark} />
          </header>
          {id === "mac" && (
            <Fold className={styles.which} title={words.whichMac.title}>
              <WhichMac />
            </Fold>
          )}
          <div className={styles.next}>
            <p className={styles.taken} aria-live="polite">
              {here && words.taken}
            </p>
            <Fold title={words.next} open={here || undefined}>
              <Steps steps={steps} either={id === "linux"} />
              {besides && (
                <p className={styles.besides}>
                  <Rich text={besides.text} /> {besides.link && <a href={`${LINKS.install}#${id}`}>{besides.link}</a>}
                </p>
              )}
            </Fold>
          </div>
        </div>
        <div className={styles.stubs}>
          {files.map((file) => (
            <Stub key={file} file={file} torn={taken === file} />
          ))}
        </div>
      </div>
    </article>
  );
}
