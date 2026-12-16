const paths = {
  play: "M7 5l12 7-12 7z",
  stop: "M7 7h10v10H7z",
  restart: "M4 12a8 8 0 1 0 2.5-5.8M4 4v4.5h4.5",
  chart: "M5 20V11M12 20V4M19 20v-6",
  pin: "M9 3h6l-1 7 4 3v2H6v-2l4-3zM12 15v6",
};

export function Icon({ name }: { name: keyof typeof paths }) {
  return (
    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={paths[name]} />
    </svg>
  );
}
