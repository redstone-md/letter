import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import { Shot, type ShotName } from "@/features/shot/shot";
import { LINKS } from "@/features/site/site";

/** Section 5: the mail program of every day, and where the mail stays. */
export function Program() {
  const { program } = useWords();
  const locale = toLocale(useLocale());
  return (
    <section id="program" className="section">
      <h2>{program.title}</h2>
      {program.views.map(({ id, name, text, alt }) => (
        <figure key={id}>
          <Shot name={id as ShotName} alt={alt} sizes="100vw" />
          <figcaption>
            <h3>{name}</h3>
            <p>{text}</p>
          </figcaption>
        </figure>
      ))}
      <h3>{program.privacy.title}</h3>
      <p>
        {program.privacy.text} <a href={LINKS.privacy[locale]}>{program.privacy.link}</a>
      </p>
    </section>
  );
}
