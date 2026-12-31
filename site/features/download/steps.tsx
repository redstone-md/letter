import { fill, Rich } from "@/features/i18n/rich";
import { Command } from "./command";
import { Dialog } from "./dialogs";
import styles from "./steps.module.css";

/** Text of a step whose last words are a command: "run `sudo …`". */
const COMMAND = /^(.*?)\s*`([^`]+)`$/s;

interface StepsProps {
  steps: readonly { id: string; text: string }[];
  /** The steps are ways for different systems, not one after the other. */
  either: boolean;
}

/** What to press after the download, in the order of the presses. */
export function Steps({ steps, either }: StepsProps) {
  const List = either ? "ul" : "ol";
  return (
    <List className={styles.steps}>
      {steps.map(({ id, text }) => {
        const [, words = text, line] = COMMAND.exec(text) ?? [];
        return (
          <li key={id}>
            <Dialog step={id} />
            <div className={styles.words}>
              <Rich text={words} />
              {line && <Command line={fill(line)} />}
            </div>
          </li>
        );
      })}
    </List>
  );
}
