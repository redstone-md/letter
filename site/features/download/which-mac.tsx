import { Rich } from "@/features/i18n/rich";
import { useWords } from "@/features/i18n/words";
import styles from "./which-mac.module.css";

/** Tells the two Macs apart. Most browsers do not say which chip a Mac has, so the reader looks it up. */
export function WhichMac() {
  const { text, arm, intel } = useWords().download.whichMac;
  return (
    <>
      <p className={styles.text}>
        <Rich text={text} />
      </p>
      <dl className={styles.lines}>
        {[arm, intel].map(({ line, take }) => (
          <div key={line}>
            <dt>{line}</dt>
            <dd>{take}</dd>
          </div>
        ))}
      </dl>
    </>
  );
}
