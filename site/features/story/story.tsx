import { useLayoutEffect, useRef } from "react";
import { useLocale } from "volt-rs/navigation";
import { DownloadButton } from "@/features/download/download-button";
import { toLocale, useWords } from "@/features/i18n/words";
import { Beat, Quotes } from "./beat";
import { Captions } from "./captions";
import { Still } from "./still";
import styles from "./story.module.css";
import { StoryPlayer } from "./story-player";

/** Sections 1 and 2: the heap with the download button, then the pull into the window. */
export function Story() {
  const { story, site } = useWords();
  const locale = toLocale(useLocale());
  const section = useRef<HTMLElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);

  useLayoutEffect(() => {
    if (!section.current || !canvas.current || document.documentElement.dataset.story !== "live") return;
    const captions = new Captions([...section.current.querySelectorAll<HTMLElement>("[data-caption]")]);
    const player = new StoryPlayer(section.current, canvas.current, captions, locale);
    void player.open();
    return () => player.close();
  }, [locale]);

  return (
    <section id="story" ref={section} className={styles.story}>
      <div className={styles.stage}>
        <div className={styles.hero}>
          <Still
            first
            name="heap"
            locale={locale}
            alt={story.heapAlt}
            wide={[2208, 943]}
            small={[806, 1402]}
            className={styles.heap}
          />
          {/* biome-ignore lint/a11y/noAriaHiddenOnFocusable: a canvas without tabindex takes no focus */}
          <canvas ref={canvas} className={styles.canvas} aria-hidden="true" />
          <div className={styles.opening} data-caption>
            <h1>{story.title}</h1>
            <p className={styles.lead}>{story.lead}</p>
            <DownloadButton />
          </div>
        </div>
        <Beat {...story.waiting} />
        <Beat
          {...story.reason}
          still={<Still name="reason" locale={locale} alt="" wide={[1656, 1035]} small={[780, 1158]} />}
        >
          <Quotes letters={story.reason.letters} />
        </Beat>
        <Beat
          {...story.order}
          download={site.nav.download}
          still={<Still name="order" locale={locale} alt={story.windowAlt} wide={[1656, 1035]} small={[780, 1158]} />}
          spoken={story.windowAlt}
        />
      </div>
    </section>
  );
}
