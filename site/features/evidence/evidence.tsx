import { useWords } from "@/features/i18n/words";
import { Shot } from "@/features/shot/shot";

/** Section 3: the card of a case and the words it rests on. */
export function Evidence() {
  const { evidence } = useWords();
  return (
    <section id="evidence" className="section">
      <h2>{evidence.title}</h2>
      <p>{evidence.text}</p>
      <Shot name="case" alt={evidence.alt} sizes="100vw" />
      <dl>
        {evidence.parts.map(({ id, name, text }) => (
          <div key={id}>
            <dt>{name}</dt>
            <dd>{text}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
