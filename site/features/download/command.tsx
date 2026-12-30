import { useRef, useState } from "react";
import { useWords } from "@/features/i18n/words";
import styles from "./steps.module.css";

/** A line for the terminal. Where the clipboard is closed, the button selects the line instead. */
export function Command({ line }: { line: string }) {
  const { copy, copied } = useWords().download;
  const code = useRef<HTMLElement>(null);
  const [done, setDone] = useState(false);
  const press = async () => {
    try {
      await navigator.clipboard.writeText(line);
      setDone(true);
    } catch {
      if (code.current) getSelection()?.selectAllChildren(code.current);
    }
  };
  return (
    <span className={styles.command}>
      <code ref={code}>{line}</code>
      <button type="button" onClick={press}>
        <span aria-live="polite">{done ? copied : copy}</span>
      </button>
    </span>
  );
}
