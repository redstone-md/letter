import { useLayoutEffect, useRef } from "react";
import { useLocale } from "volt-rs/navigation";
import { DownloadButton } from "@/features/download/download-button";
import { toLocale, useWords } from "@/features/i18n/words";
import { BEATS } from "./beats";
import styles from "./story.module.css";
import { StoryPlayer } from "./story-player";

/** Sections 1 and 2: the heap with the download button, then the pull into the window. */
export function Story() {
  const { story } = useWords();
  const locale = toLocale(useLocale());
  const section = useRef<HTMLElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);

  useLayoutEffect(() => {
    if (!section.current || !canvas.current || document.documentElement.dataset.story !== "live") return;
    const target = section.current;
    const player = new StoryPlayer(target, canvas.current, (progress) => {
      target.style.setProperty("--progress", progress.toFixed(4));
    });
    void player.open(locale);
    return () => player.close();
  }, [locale]);

  return (
    <section id="story" ref={section} className={styles.story}>
      <div className={styles.stage}>
        {/* biome-ignore lint/a11y/noAriaHiddenOnFocusable: a canvas without tabindex takes no focus */}
        <canvas ref={canvas} className={styles.canvas} aria-hidden="true" />
        <div className={styles.first}>
          <h1>{story.title}</h1>
          <p>{story.lead}</p>
          <DownloadButton />
        </div>
        {BEATS.map(({ id }) => (
          <div key={id} className={styles.beat}>
            <h2>{story[id].title}</h2>
            <p>{story[id].text}</p>
          </div>
        ))}
        <ul>
          {story.reason.letters.map(({ from, lang, quote, meaning }) => (
            <li key={from}>
              <b>{from}</b> <q lang={lang}>{quote}</q> {meaning}
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
