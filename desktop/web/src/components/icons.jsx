const base = { fill: "none", stroke: "currentColor", strokeWidth: 1.75, strokeLinecap: "round", strokeLinejoin: "round" };

export const Check = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
);
export const Cross = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M7 7l10 10M17 7L7 17" /></svg>
);
export const Bluetooth = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M7 7l10 10-5 4V3l5 4L7 17" /></svg>
);
export const Wifi = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}>
    <path d="M2.5 9a14 14 0 0 1 19 0M5.5 12.5a9.5 9.5 0 0 1 13 0M8.5 16a5 5 0 0 1 7 0" />
    <circle cx="12" cy="19.2" r="0.9" fill="currentColor" />
  </svg>
);
export const Card = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M7 3h7l4 4v14H7zM10 3v4M13 3v4" /></svg>
);
export const Download = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M12 4v11m0 0l-4.5-4.5M12 15l4.5-4.5M5 19.5h14" /></svg>
);
export const Camera = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}>
    <rect x="3" y="6.5" width="14" height="11" rx="2.5" />
    <path d="M17 10.5l4-2.5v8l-4-2.5" />
    <circle cx="10" cy="12" r="2.6" />
  </svg>
);
export const Sun = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}>
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4" />
  </svg>
);
export const Moon = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z" /></svg>
);
export const Chevron = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M9 6l6 6-6 6" /></svg>
);
export const Folder = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M3 7.5A1.5 1.5 0 0 1 4.5 6H9l2 2h8.5A1.5 1.5 0 0 1 21 9.5v8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z" /></svg>
);
export const Power = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M12 3v8M7 6.3a7.5 7.5 0 1 0 10 0" /></svg>
);
export const ArrowLeft = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><path d="M19 12H5m0 0l6-6m-6 6l6 6" /></svg>
);
export const Gear = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}>
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
  </svg>
);
export const Phone = (p) => (
  <svg viewBox="0 0 24 24" {...base} {...p}><rect x="7" y="2.5" width="10" height="19" rx="2.5" /><path d="M11 18.5h2" /></svg>
);
