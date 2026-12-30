import { useEffect, useRef } from "react";
import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import { DownloadArrow } from "./arrow";
import styles from "./header.module.css";
import { Logo } from "./logo";
import { home, REPOSITORY } from "./site";

/** Stays in sight on the whole page, so the download is always one press away. */
export function Header() {
  const { nav, skip } = useWords().site;
  const locale = toLocale(useLocale());
  const header = useRef<HTMLElement>(null);

  useEffect(() => {
    const events = new AbortController();
    const mark = () => header.current?.toggleAttribute("data-scrolled", scrollY > 24);
    addEventListener("scroll", mark, { passive: true, signal: events.signal });
    mark();
    return () => events.abort();
  }, []);

  return (
    <header ref={header} className={styles.header}>
      <a className={styles.skip} href="#download">
        {skip}
      </a>
      <a className={styles.brand} href={home(locale)}>
        <Logo className={styles.logo} />
        Letter
      </a>
      <nav className={styles.nav} aria-label={nav.label}>
        <a className={styles.wide} href="#evidence">
          {nav.how}
        </a>
        <a className={styles.wide} href={REPOSITORY}>
          {nav.source}
        </a>
        <Languages />
        <a className={styles.get} href="#download">
          <DownloadArrow className={styles.arrow} />
          {nav.download}
        </a>
      </nav>
    </header>
  );
}

/** Plain links: the Link of volt would keep the choice in a cookie, and this site sets none. */
function Languages() {
  return toLocale(useLocale()) === "ru" ? (
    <a href={home("en")} lang="en" hrefLang="en">
      English
    </a>
  ) : (
    <a href={home("ru")} lang="ru" hrefLang="ru">
      Русский
    </a>
  );
}
