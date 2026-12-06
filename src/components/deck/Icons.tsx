// Transport-key glyphs. Drawn as SVG so they look the same on every Windows font.
// Media symbols are not mirrored in Arabic: play points the same way everywhere.
const base = { width: 14, height: 14, viewBox: "0 0 16 16", "aria-hidden": true } as const;

export const PauseIcon = () => (
  <svg {...base} fill="currentColor">
    <rect x="3" y="2" width="3.5" height="12" rx="1" />
    <rect x="9.5" y="2" width="3.5" height="12" rx="1" />
  </svg>
);

export const PlayIcon = () => (
  <svg {...base} fill="currentColor">
    <path d="M4 2.2v11.6c0 .6.7 1 1.2.6l8.4-5.8c.4-.3.4-.9 0-1.2L5.2 1.6C4.7 1.2 4 1.6 4 2.2Z" />
  </svg>
);

export const StopIcon = () => (
  <svg {...base} fill="currentColor">
    <rect x="3" y="3" width="10" height="10" rx="1.5" />
  </svg>
);

export const RetryIcon = () => (
  <svg {...base} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
    <path d="M13 8a5 5 0 1 1-1.5-3.6" />
    <path d="M13 2.5V5h-2.5" />
  </svg>
);

export const CloseIcon = () => (
  <svg {...base} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round">
    <path d="M4 4l8 8M12 4l-8 8" />
  </svg>
);
