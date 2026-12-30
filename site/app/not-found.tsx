import { type Locale, wordsOf } from "@/features/i18n/words";
import { Logo } from "@/features/site/logo";
import { home } from "@/features/site/site";
import styles from "./not-found.module.css";

const LOCALES: readonly Locale[] = ["en", "ru"];

export const metadata = { title: "Letter: 404", robots: { index: false } };

/** GitHub Pages has one page for every wrong address, so it speaks both languages. */
export default function NotFound() {
  return (
    <main className={styles.page}>
      <div className={styles.envelope}>
        <Logo className={styles.logo} />
        <h1>404</h1>
        <div className={styles.lines}>
          {LOCALES.map((locale) => {
            const { missing } = wordsOf(locale).site;
            return (
              <section key={locale} lang={locale}>
                <h2>{missing.title}</h2>
                <p>
                  <a href={home(locale)}>{missing.home}</a>
                  <a href={`${home(locale)}#download`}>{missing.download}</a>
                </p>
              </section>
            );
          })}
        </div>
      </div>
    </main>
  );
}
