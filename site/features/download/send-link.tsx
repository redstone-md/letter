import type { MouseEvent, ReactNode } from "react";
import { useLocale } from "volt-rs/navigation";
import { toLocale, useWords } from "@/features/i18n/words";
import { home, ORIGIN } from "@/features/site/site";

/** Sends the address of this page to the computer: through the share sheet of the phone, or as a mail to oneself. */
export function SendLink({ className, children }: { className?: string; children: ReactNode }) {
  const { mail } = useWords().download;
  const address = ORIGIN + home(toLocale(useLocale()));
  const letter = `mailto:?subject=${encodeURIComponent(mail.subject)}&body=${encodeURIComponent(`${mail.body} ${address}`)}`;
  const share = (event: MouseEvent) => {
    if (!navigator.share) return;
    event.preventDefault();
    // Closing the sheet without a choice rejects the promise; there is nothing to repair then.
    navigator.share({ title: mail.subject, url: address }).catch(() => undefined);
  };
  return (
    <a className={className} href={letter} onClick={share}>
      {children}
    </a>
  );
}
