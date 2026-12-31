/** The logo of the program, from crates/letter-app/assets/icons/logo-*.svg. The name beside it is the text. */
export function Logo({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 20 16" aria-hidden="true">
      <rect width="20" height="16" rx="2" fill="#fff" />
      <path d="M12 0H18A2 2 0 0 1 20 2V11L16 8.6L12 11Z" fill="#ffc72c" />
      <path d="M1 2.2L10 9.4L19 2.2" fill="none" stroke="#1b2550" strokeWidth="1.6" />
    </svg>
  );
}
