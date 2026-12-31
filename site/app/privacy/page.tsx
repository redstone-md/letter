import type { Metadata } from "volt-rs";
import { toLocale, wordsOf } from "@/features/i18n/words";
import { Privacy } from "@/features/privacy/privacy";
import { Footer } from "@/features/site/footer";
import { Header } from "@/features/site/header";
import { home, ORIGIN } from "@/features/site/site";

export function generateMetadata({ locale }: { locale: string }): Metadata {
  const language = toLocale(locale);
  const { metaTitle, description } = wordsOf(language).privacy;
  const url = ORIGIN + home(language, "privacy/");
  return {
    title: metaTitle,
    description,
    alternates: { canonical: url },
    openGraph: { title: metaTitle, description, url },
  };
}

export default function Page() {
  return (
    <>
      <Header page="privacy/" />
      <Privacy />
      <Footer />
    </>
  );
}
