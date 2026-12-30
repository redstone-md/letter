import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import styles from "./footer.module.css";
import { LINKS, REPOSITORY } from "./site";

export function Footer() {
  const { footer } = useWords().site;
  const locale = toLocale(useLocale());
  const links = [
    [footer.source, REPOSITORY],
    [footer.docs, LINKS.docs[locale]],
    [footer.releases, LINKS.releases],
    [footer.report, LINKS.issues],
    [footer.licence, LINKS.licence],
  ] as const;
  return (
    <footer className={styles.footer}>
      <p>{footer.text}</p>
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
