import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import { Shot, type ShotName, shotAddress } from "./shot";
import styles from "./zoom-shot.module.css";

interface ZoomShotProps {
  /** The picture that opens in full size. */
  name: ShotName;
  alt: string;
  /** The picture on the page. */
  children: ReactNode;
}

/** A screenshot that opens in full size. Without a script it is a link to the picture. */
export function ZoomShot({ name, alt, children }: ZoomShotProps) {
  const { shot } = useWords().site;
  const locale = toLocale(useLocale());
  const [open, setOpen] = useState(false);
  const show = (event: MouseEvent) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    setOpen(true);
  };
  return (
    <>
      <a className={styles.link} href={shotAddress(name, "light", locale)} onClick={show}>
        {children}
        <span className={styles.badge}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7" />
          </svg>
          {shot.open}
        </span>
      </a>
      {open && <Viewer name={name} alt={alt} onClose={() => setOpen(false)} />}
    </>
  );
}

function Viewer({ name, alt, onClose }: Omit<ZoomShotProps, "children"> & { onClose: () => void }) {
  const { shot } = useWords().site;
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className={styles.viewer} aria-label={shot.label} onClose={onClose}>
      <form method="dialog">
        <button type="submit" className={styles.close}>
          {shot.close}
        </button>
      </form>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys move the picture */}
      <section className={styles.scroller} tabIndex={0} aria-label={shot.label}>
        <Shot name={name} alt={alt} sizes="max(100vw, 1280px)" />
      </section>
    </dialog>
  );
}
