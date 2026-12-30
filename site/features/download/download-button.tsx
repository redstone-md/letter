import { Rich } from "@/features/i18n/rich";
import { useWords } from "@/features/i18n/words";
import { FILES, type FileId } from "@/features/release/release";
import { DownloadArrow } from "@/features/site/arrow";
import styles from "./download-button.module.css";
import { SendLink } from "./send-link";
import { takeFile } from "./taken";

const FILE_BUTTONS = ["windows", "macArm", "macIntel", "deb"] as const satisfies readonly FileId[];

/**
 * The button for the computer of the visitor. All variants are in the page; data-system and data-chip on html decide
 * which one is seen, so the right one stands there before any script of the page has run.
 */
export function DownloadButton() {
  const { button, terms, all } = useWords().download;
  return (
    <div className={styles.group}>
      {FILE_BUTTONS.map((id) => (
        <a key={id} className={`${styles.button} ${styles[id]}`} href={FILES[id]} onClick={() => start(id)}>
          <DownloadArrow className={styles.arrow} />
          <Label {...button[id]} />
        </a>
      ))}
      <SendLink className={`${styles.button} ${styles.phone}`}>
        <Label {...button.phone} />
      </SendLink>
      <a className={`${styles.button} ${styles.any}`} href="#download">
        <DownloadArrow className={styles.arrow} />
        <Label {...button.any} />
      </a>
      <p className={styles.terms}>
        <Rich text={terms} /> <a href="#download">{all}</a>
      </p>
    </div>
  );
}

function Label({ name, note }: { name: string; note: string }) {
  return (
    <span>
      <b>{name}</b>
      <small>{note}</small>
    </span>
  );
}

/** The browser starts the download by itself; the page goes on to what to press next. */
function start(file: FileId): void {
  takeFile(file);
  document.getElementById("download")?.scrollIntoView();
}
