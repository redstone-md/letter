import { Declared } from "@/features/declared/declared";
import { Download } from "@/features/download/download";
import { Evidence } from "@/features/evidence/evidence";
import { Places } from "@/features/places/places";
import { Program } from "@/features/program/program";
import { Footer } from "@/features/site/footer";
import { Header } from "@/features/site/header";
import { Story } from "@/features/story/story";

export default function Page() {
  return (
    <>
      <Header />
      <main>
        <Story />
        <Evidence />
        <Places />
        <Program />
        <Download />
        <Declared />
      </main>
      <Footer />
    </>
  );
}
