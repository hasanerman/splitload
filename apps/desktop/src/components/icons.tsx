import type { ReactNode } from "react";

type P = { size?: number };

function Svg({ size = 16, children }: P & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const PauseIcon = (p: P) => (
  <Svg {...p}>
    <path d="M5.5 3.5v9M10.5 3.5v9" />
  </Svg>
);

export const PlayIcon = (p: P) => (
  <Svg {...p}>
    <path d="M5.5 3.5l7 4.5-7 4.5z" />
  </Svg>
);

export const RetryIcon = (p: P) => (
  <Svg {...p}>
    <path d="M13 8a5 5 0 1 1-1.6-3.7M13 2.5v2.8h-2.8" />
  </Svg>
);

export const FolderIcon = (p: P) => (
  <Svg {...p}>
    <path d="M2.5 4.5a1 1 0 0 1 1-1h3l1.5 1.5h4.5a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1z" />
  </Svg>
);

export const OpenIcon = (p: P) => (
  <Svg {...p}>
    <path d="M6 3.5H3.5v9h9V10M9 3.5h3.5V7M12.5 3.5L7.5 8.5" />
  </Svg>
);

export const RemoveIcon = (p: P) => (
  <Svg {...p}>
    <path d="M4 4l8 8M12 4l-8 8" />
  </Svg>
);

export const PlusIcon = (p: P) => (
  <Svg {...p}>
    <path d="M8 3.5v9M3.5 8h9" />
  </Svg>
);

export const CheckIcon = (p: P) => (
  <Svg {...p}>
    <path d="M3.5 8.5l3 3 6-7" />
  </Svg>
);

export const GearIcon = (p: P) => (
  <Svg {...p}>
    <path d="M8 10.2a2.2 2.2 0 1 0 0-4.4 2.2 2.2 0 0 0 0 4.4z" />
    <path d="M13 8.9V7.1l-1.6-.4a3.8 3.8 0 0 0-.4-1l.9-1.4-1.2-1.2-1.4.9a3.8 3.8 0 0 0-1-.4L7.9 2H6.1l-.4 1.6a3.8 3.8 0 0 0-1 .4l-1.4-.9-1.2 1.2.9 1.4a3.8 3.8 0 0 0-.4 1L1 7.1v1.8l1.6.4c.1.4.2.7.4 1l-.9 1.4 1.2 1.2 1.4-.9c.3.2.6.3 1 .4l.4 1.6h1.8l.4-1.6c.4-.1.7-.2 1-.4l1.4.9 1.2-1.2-.9-1.4c.2-.3.3-.6.4-1z" />
  </Svg>
);

export function Mark({ size = 18 }: P) {
  return (
    <svg width={size} height={size} viewBox="0 0 18 18" aria-hidden="true">
      <rect x="1" y="4" width="16" height="2" rx="1" fill="var(--channel)" />
      <rect x="1" y="4" width="11" height="2" rx="1" fill="var(--current)" />
      <rect x="1" y="8" width="16" height="2" rx="1" fill="var(--channel)" />
      <rect x="1" y="8" width="6" height="2" rx="1" fill="var(--current)" />
      <rect x="8" y="8" width="4" height="2" rx="1" fill="var(--current)" />
      <rect x="1" y="12" width="16" height="2" rx="1" fill="var(--channel)" />
      <rect x="1" y="12" width="14" height="2" rx="1" fill="var(--current-dim)" />
    </svg>
  );
}
