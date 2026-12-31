import { Fragment } from "react";

import { VERSION } from "@/features/release/release";

const MARKS = /(\[[^\]]+\]|`[^`]+`)/;

export function fill(text: string): string {
  return text.replaceAll("{version}", VERSION);
}

/** Text of the dictionary: [name] is something to press or open, `text` is a command, {version} is the release. */
export function Rich({ text }: { text: string }) {
  return fill(text)
    .split(MARKS)
    .map((part, index) => {
      const inner = part.slice(1, -1);
      // The parts of one sentence never change places.
      const key = `${index}-${part}`;
      if (part.startsWith("[")) return <b key={key}>{inner}</b>;
      if (part.startsWith("`")) return <code key={key}>{inner}</code>;
      return <Fragment key={key}>{part}</Fragment>;
    });
}
