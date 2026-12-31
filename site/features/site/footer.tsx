import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import styles from "./footer.module.css";
import { Logo } from "./logo";
import { home, LINKS, REPOSITORY } from "./site";

export function Footer() {
  const { footer } = useWords().site;
  const locale = toLocale(useLocale());
  const links = [
    [footer.source, REPOSITORY],
    [footer.docs, LINKS.docs[locale]],
    [footer.releases, LINKS.releases],
    [footer.privacy, home(locale, "privacy/")],
    [footer.report, LINKS.issues],
    [footer.licence, LINKS.licence],
  ] as const;
  return (
    <footer className={styles.footer}>
      <div>
        <p className={styles.brand}>
          <Logo className={styles.logo} />
          Letter
        </p>
        <p className={styles.text}>{footer.text}</p>
      </div>
      <ul>
        {links.map(([name, address]) => (
          <li key={address}>
            <a href={address}>{name}</a>
          </li>
        ))}
      </ul>
    </footer>
  );
}
