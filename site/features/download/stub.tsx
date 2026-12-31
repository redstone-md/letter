import { useWords } from "@/features/i18n/words";
import { FILES, type FileId } from "@/features/release/release";
import { DownloadArrow } from "@/features/site/arrow";
import cut from "./cut.module.css";
import styles from "./stub.module.css";
import { takeFile } from "./taken";

/** The download button of one file. It tears off when the file was taken. */
export function Stub({ file, torn }: { file: FileId; torn: boolean }) {
  const { get, again, files } = useWords().download;
  const { name, note } = files[file];
  return (
    <a
      className={`${styles.stub} ${cut.corners}`}
      href={FILES[file]}
      data-file={file}
      data-torn={torn || undefined}
      onClick={() => takeFile(file)}
    >
      <span className={styles.label}>
        <DownloadArrow className={styles.arrow} />
        <span className={styles.get}>{torn ? again : get}</span>
        <span className={styles.file}>{name}</span>
        <small>{note}</small>
      </span>
    </a>
  );
}
