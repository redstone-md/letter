import { useId } from "react";
import { useWords } from "@/features/i18n/words";
import { VERSION } from "@/features/release/release";

/** The stamp on the ticket of the visitor's own system. The ticket says the same in words. */
export function Postmark({ className }: { className?: string }) {
  const { yours } = useWords().download;
  const circle = useId();
  return (
    <svg className={className} viewBox="0 0 190 130" fill="none" stroke="currentColor" aria-hidden="true">
      <circle cx="65" cy="65" r="61" strokeWidth="3.5" />
      <circle cx="65" cy="65" r="38" strokeWidth="2" />
      <path id={circle} d="M65 111a46 46 0 1 1 .1 0" stroke="none" />
      <text fill="currentColor" stroke="none" fontSize="13" fontWeight="700">
        <textPath href={`#${circle}`} textLength="282">
          {`${yours} ·`.toUpperCase()}
        </textPath>
      </text>
      <text x="65" y="73" fill="currentColor" stroke="none" fontSize="23" fontWeight="700" textAnchor="middle">
        {VERSION}
      </text>
      {[34, 50, 66, 82, 98].map((y) => (
        <path key={y} d={`M${y === 34 || y === 98 ? 121 : 128} ${y}q8-7 16 0t16 0 16 0 16 0`} strokeWidth="3" />
      ))}
    </svg>
  );
}
