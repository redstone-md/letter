import { type ReactNode, useId, useState } from "react";
import styles from "./fold.module.css";

interface FoldProps {
  title: string;
  /** Opens the part from outside until the reader presses the title. */
  open?: boolean;
  className?: string;
  children: ReactNode;
}

/**
 * A part of a ticket under a title. It can be folded only on the tickets of other systems; on the
 * visitor's own ticket and without a script it always stands open. The style sheet decides, so nothing jumps.
 */
export function Fold({ title, open, className = "", children }: FoldProps) {
  const id = useId();
  const [pressed, setPressed] = useState<boolean>();
  const shown = pressed ?? open ?? false;
  return (
    <div className={`${styles.fold} ${className}`} data-open={shown || undefined}>
      <h4 className={styles.title}>{title}</h4>
      <h4 className={styles.press}>
        <button type="button" aria-expanded={shown} aria-controls={id} onClick={() => setPressed(!shown)}>
          <svg viewBox="0 0 12 12" aria-hidden="true">
            <path d="M4 2l4 4-4 4" />
          </svg>
          {title}
        </button>
      </h4>
      <div id={id} className={styles.content}>
        {children}
      </div>
    </div>
  );
}
