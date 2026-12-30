import { useRef, useState } from "react";
import { useWords } from "@/features/i18n/words";
import { useEntrance } from "@/features/motion/use-entrance";
import { Shot, type ShotName } from "@/features/shot/shot";
import shots from "@/features/shot/shots.json";
import { ZoomShot } from "@/features/shot/zoom-shot";
import styles from "./evidence.module.css";
import { PARTS, type PartId } from "./parts";

const PANE = shots["case-pane"].crop as Crop;
const CARD = shots["case-card"].crop as Crop;
type Crop = [number, number, number, number];

/**
 * Section 3: the message, its card and four notes on the card. A note lights the part it speaks of. The ribbon of the
 * story ends here: it leaves the heap above and becomes the flag of the card.
 */
export function Evidence() {
  const { evidence } = useWords();
  const figure = useRef<HTMLDivElement>(null);
  const [lit, setLit] = useState<string | null>(null);
  useEntrance(figure);
  const top = (y: number) => `${((y - PANE[1]) / PANE[3]) * 100}%`;
  return (
    <section id="evidence" className={`section ${styles.evidence}`}>
      <div className={styles.head}>
        <h2>{evidence.title}</h2>
        <p>{evidence.text}</p>
      </div>
      <div ref={figure} className={styles.figure}>
        <ZoomShot name="case" alt={evidence.alt}>
          <Lit className={styles.pane} name="case-pane" crop={PANE} lit={lit} sizes="(min-width: 74rem) 70vw, 92vw" />
          <span className={styles.ribbon} aria-hidden="true" />
          <Lit className={styles.card} name="case-card" crop={CARD} lit={lit} sizes="92vw" />
        </ZoomShot>
        <svg
          className={styles.leaders}
          viewBox={`0 ${PANE[1]} 100 ${PANE[3]}`}
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          {evidence.parts.map(({ id }) => (
            <path
              key={id}
              data-lit={lit === id || undefined}
              d={`M0 ${PARTS[id as PartId].row}H62V${PARTS[id as PartId].note}H100`}
            />
          ))}
        </svg>
        <ul className={styles.notes}>
          {evidence.parts.map(({ id, name, text }) => (
            <li key={id} style={{ top: top(PARTS[id as PartId].note) }}>
              <button
                type="button"
                aria-pressed={lit === id}
                onClick={() => setLit(id)}
                onFocus={() => setLit(id)}
                onBlur={() => setLit(null)}
                onPointerEnter={() => setLit(id)}
                onPointerLeave={() => setLit(null)}
              >
                <b>{name}</b>
                <span>{text}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}

interface LitProps {
  name: ShotName;
  crop: Crop;
  lit: string | null;
  sizes: string;
  className?: string;
}

/** A crop of the screenshot with a shade that leaves open what is explained. */
function Lit({ name, crop, lit, sizes, className }: LitProps) {
  const { alt } = useWords().evidence;
  const [left, top, width, height] = crop;
  return (
    <span className={className}>
      <Shot name={name} alt={alt} sizes={sizes} />
      <svg viewBox={crop.join(" ")} aria-hidden="true">
        {Object.entries(PARTS).map(([id, { boxes }]) => {
          const inside = boxes.filter(([x, y]) => x >= left && y >= top && y < top + height);
          const holes = inside.map(([x, y, w, h]) => `M${x} ${y}h${w}v${h}h${-w}z`).join("");
          return (
            holes && (
              <g key={id} data-lit={lit === id || undefined}>
                <path
                  className={styles.shade}
                  fillRule="evenodd"
                  d={`M${left} ${top}h${width}v${height}H${left}z${holes}`}
                />
                <path className={styles.ring} d={holes} />
              </g>
            )
          );
        })}
      </svg>
    </span>
  );
}
