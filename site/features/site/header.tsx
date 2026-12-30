import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import styles from "./header.module.css";
import { Logo } from "./logo";
import { home, REPOSITORY } from "./site";

/** Stays in sight on the whole page, so the download is always one press away. */
export function Header() {
  const { nav, skip } = useWords().site;
  const locale = toLocale(useLocale());
  return (
    <header className={styles.header}>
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
