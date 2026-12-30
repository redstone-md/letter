import type { ReactNode } from "react";
import { useWords } from "@/features/i18n/words";
import { Logo } from "@/features/site/logo";
import styles from "./dialogs.module.css";

/**
 * Small drawings of what the system shows, by the id of the step. The ring marks what to press. The step says the same
 * in words, so the drawings are hidden from screen readers.
 */
export function Dialog({ step }: { step: string }) {
  const { dialogs } = useWords().download;
  switch (step) {
    case "extract":
      return (
        <Drawing className={styles.menu}>
          <span>{dialogs.extract.other}</span>
          <span className={styles.press}>{dialogs.extract.press}</span>
        </Drawing>
      );
    case "start":
      return (
        <Drawing className={styles.menu}>
          <span className={styles.press}>
            <Logo />
            letter.exe
          </span>
          <span>
            <i />
            letter-cli.exe
          </span>
        </Drawing>
      );
    case "smartscreen":
      return (
        <Drawing className={styles.screen}>
          <strong>{dialogs.smartscreen.title}</strong>
          <span className={`${styles.press} ${styles.more}`}>{dialogs.smartscreen.first}</span>
          <span className={styles.row}>
            <span className={styles.press}>{dialogs.smartscreen.press}</span>
            <span>{dialogs.smartscreen.other}</span>
          </span>
        </Drawing>
      );
    case "drag":
      return (
        <Drawing className={styles.drag}>
          <span>
            <Logo />
            Letter
          </span>
          <svg className={styles.way} viewBox="0 0 60 16" aria-hidden="true">
            <path d="M2 8h52m-6-6 6 6-6 6" />
          </svg>
          <span>
            <i />
            {dialogs.drag.folder}
          </span>
        </Drawing>
      );
    case "done":
      return (
        <Drawing className={styles.alert}>
          <strong>{dialogs.done.title}</strong>
          <span>{dialogs.done.other}</span>
          <span className={styles.press}>{dialogs.done.press}</span>
        </Drawing>
      );
    case "allow":
      return (
        <Drawing className={styles.setting}>
          <strong>{dialogs.allow.title}</strong>
          <span className={styles.press}>{dialogs.allow.press}</span>
        </Drawing>
      );
    default:
      return null;
  }
}

function Drawing({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <div className={styles.frame} aria-hidden="true">
      <div className={`${styles.drawing} ${className}`}>{children}</div>
    </div>
  );
}
