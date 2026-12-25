// A path pulled tight around a corner. The body takes the colour of the words beside it.
export function Mark({ size = 22 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path d="M9 10h13v12H9z" fill="currentColor" />
      <path d="M3.5 20.5 7.5 8.5 20.5 4" fill="none" stroke="var(--gold)" strokeWidth="2.6" strokeLinejoin="round" strokeLinecap="round" />
    </svg>
  );
}
