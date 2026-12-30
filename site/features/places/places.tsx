import { useWords } from "@/features/i18n/words";

/** Section 4: the rack with one shelf for each place a message can go to. */
export function Places() {
  const { places } = useWords();
  return (
    <section id="places" className="section">
      <h2>{places.title}</h2>
      <p>{places.text}</p>
      <ul>
        {places.places.map(({ id, name, text, example }) => (
          <li key={id}>
            <h3>{name}</h3>
            <p>{text}</p>
            {example && (
              <p>
                <b>{example.from}</b> <span lang="en">{example.subject}</span> {example.note}
              </p>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}
