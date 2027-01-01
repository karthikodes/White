// The drawings on the buttons.
import type { Shape } from "./look.ts";

/** One line, for small buttons. */
export const SHAPE_ICONS: Record<Shape, string> = {
  rounded: `<rect x="2.5" y="4.5" width="15" height="11" rx="3.2"/>`,
  rectangle: `<rect x="2.5" y="4.5" width="15" height="11" rx=".6"/>`,
  pill: `<rect x="2" y="5.5" width="16" height="9" rx="4.5"/>`,
  ellipse: `<ellipse cx="10" cy="10" rx="8" ry="5.8"/>`,
  diamond: `<path d="M10 2.6 17.8 10 10 17.4 2.2 10z"/>`,
  layer: `<path d="M6.5 6.5h3.4v11H6.5zM6.5 6.5l3.6-4h3.4l-3.6 4M13.5 2.5v11l-3.6 4"/>`,
  block: `<path d="M5.5 6.5h5v11h-5zM5.5 6.5l3.6-4h5l-3.6 4M14.1 2.5v11l-3.6 4M5.5 10.2l5-1.6M5.5 13.6l5-1.6"/>`,
  neurons: `<circle cx="4" cy="6.5" r="1.7"/><circle cx="4" cy="13.5" r="1.7"/><circle cx="16" cy="10" r="1.7"/><circle cx="10" cy="3.8" r="1.7"/><circle cx="10" cy="10" r="1.7"/><circle cx="10" cy="16.2" r="1.7"/><path d="M5.5 5.8l3-1.2M5.5 7.3l3 2M5.5 12.7l3-2M5.5 14.2l3 1.2M11.5 4.7l3.2 4.2M11.7 10h2.6M11.5 15.3l3.2-4.2"/>`,
  frame: `<rect x="3" y="3.2" width="14" height="9.4" rx="2.4"/><path d="M6 16.4h8"/>`,
  cylinder: `<path d="M4 5.6c0-1.6 2.7-2.6 6-2.6s6 1 6 2.6v8.8c0 1.6-2.7 2.6-6 2.6s-6-1-6-2.6zM4 5.6c0 1.6 2.7 2.6 6 2.6s6-1 6-2.6"/>`,
};
export const LINES = {
  inside: "M3.5 3.5h13v13h-13zM8 8h4.5v4.5H8z",
  eye: "M2.5 10S5.2 5 10 5s7.5 5 7.5 5-2.7 5-7.5 5-7.5-5-7.5-5zM10 7.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4z",
  open: "M8.5 4.5H4.5v11h11v-4M11 3.5h5.5V9M16.5 3.5 9.5 10.5",
  pages: "M3 5h4v7H3zM8.5 5h4v7h-4zM14 5h3v7h-3M3 15.5h14",
  note: "M3.5 3.5h9l4 4v9h-13zM12.5 3.5v4h4",
  text: "M4.5 6V4.2h11V6M10 4.2v11.6M7.8 15.8h4.4",
  tidy: `<rect x="2.6" y="7.4" width="5" height="5.2" rx="1.2"/><rect x="12.4" y="2.8" width="5" height="5.2" rx="1.2"/><rect x="12.4" y="12" width="5" height="5.2" rx="1.2"/><path d="M7.6 10h2.4V5.4h2.4M10 10v4.6h2.4"/>`,
  connect: `<circle cx="4" cy="14.6" r="1.9"/><path d="M6 14.6h3q2 0 2-2V8q0-2 2-2h3M13.6 3.4 16.4 6l-2.8 2.6"/>`,
  copy: `<rect x="6.6" y="6.6" width="10.4" height="10.4" rx="2.2"/><path d="M13.2 6.6V5.2A2.2 2.2 0 0 0 11 3H5.2A2.2 2.2 0 0 0 3 5.2V11a2.2 2.2 0 0 0 2.2 2.2h1.4"/>`,
  bin: "M3.6 5.6h12.8M8 5.4V3.4h4v2M5.2 5.8l.8 10.8h8l.8-10.8M8.4 9v4.4M11.6 9v4.4",
  done: "M4 10.6 8.2 14.8 16.4 5.6",
  size: "M2.6 15.4 6.4 5.2l3.8 10.2M3.9 12.2h5M12 15.4l2.5-6.4 2.5 6.4M12.8 13.4h3.4",
  chart: "M3 16.8h14M5.6 13.8V9.6M10 13.8V4.4M14.4 13.8V7.2",
  table: "M3 6a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 8.2h14M3 12h14M8 8.2V16",
  row: `<rect x="2.8" y="3.5" width="14.4" height="13" rx="2"/><path d="M2.8 8h14.4v4.2H2.8z" fill="currentColor"/>`,
  column: `<rect x="2.8" y="3.5" width="14.4" height="13" rx="2"/><path d="M7.8 3.5h4.4v13H7.8z" fill="currentColor"/>`,
  left: "M3 5h14M3 10h8M3 15h11",
  centre: "M3 5h14M6 10h8M4.5 15h11",
  right: "M3 5h14M9 10h8M6 15h11",
  list: `<path d="M8 5h9M8 10h9M8 15h9"/><g fill="currentColor" stroke="none"><circle cx="4" cy="5" r="1.4"/><circle cx="4" cy="10" r="1.4"/><circle cx="4" cy="15" r="1.4"/></g>`,
  tasks: "M9.5 5.5H17M9.5 14.5H17M2.8 5.4l1.5 1.5 2.7-3M3 12.4h4v4H3z",
  link: "M8.4 11.6a3.2 3.2 0 0 0 4.6 0l2.6-2.6a3.2 3.2 0 0 0-4.6-4.6l-1 1M11.6 8.4a3.2 3.2 0 0 0-4.6 0L4.4 11a3.2 3.2 0 0 0 4.6 4.6l1-1",
  more: `<g fill="currentColor" stroke="none"><circle cx="4.5" cy="10" r="1.7"/><circle cx="10" cy="10" r="1.7"/><circle cx="15.5" cy="10" r="1.7"/></g>`,
  ask: "M4.6 3.6h10.8a2 2 0 0 1 2 2v6.2a2 2 0 0 1-2 2H9.8L6 17v-3.2H4.6a2 2 0 0 1-2-2V5.6a2 2 0 0 1 2-2z",
  meaning: `<circle cx="10" cy="10" r="7.4" stroke-dasharray="3 2.6"/><path d="M10 7v6M7 10h6"/>`,
  write: "M3.4 16.6l1-3.8L13.6 3.6a1.8 1.8 0 0 1 2.6 0l.2.2a1.8 1.8 0 0 1 0 2.6L7.2 15.6zM11.8 5.4l2.8 2.8",
  undo: "M7.2 4 3.4 7.8l3.8 3.8M3.8 7.8h8a4.4 4.4 0 0 1 0 8.8H8.6",
  redo: "M12.8 4l3.8 3.8-3.8 3.8M16.2 7.8h-8a4.4 4.4 0 0 0 0 8.8h3.2",
  menu: "M3.5 5.5h13M3.5 10h13M3.5 14.5h13",
  send: "M10 16.5v-13M4.8 8.7 10 3.5l5.2 5.2",
  aim: `<path d="M15.8 11.4a7 5.6 0 1 0-6.4 3.3" stroke-dasharray="2.6 2.7"/><path d="M11 10.5l6.5 2.6-2.9 1.2-1.2 2.9z" fill="currentColor"/>`,
  look: `<path d="M10 2.6a7.4 7.4 0 1 0 0 14.8c1.5 0 2-.9 1.6-2-.5-1.4.2-2.5 1.7-2.5h1.7a2.4 2.4 0 0 0 2.4-2.4C17.4 6 14.1 2.6 10 2.6z"/><g fill="currentColor" stroke="none"><circle cx="6.3" cy="9.6" r="1.2"/><circle cx="8.8" cy="6.2" r="1.2"/><circle cx="12.8" cy="6.8" r="1.2"/></g>`,
  export: "M10 12.6V3.2M6.2 6.8 10 3l3.8 3.8M3.6 11.8v3a2 2 0 0 0 2 2h8.8a2 2 0 0 0 2-2v-3",
};

/** The dock, on the same square of 20. Lines in the colour of the words, never coloured. */
export const ART: Record<string, string> = {
  eraser: "M11.8 3.6 17 8.8l-7.4 7.4H6.4L3 12.8zM7.6 7.8l5.2 5.2M9.6 16.2H17",
  select: "M4.2 3.4 16.6 8.3l-5.4 1.8-2.1 5.5z",
  section: `<path d="M3 3.2h6.5"/><rect x="2.6" y="6.2" width="14.8" height="11" rx="3"/>`,
  arrow: "M3.8 16.2 15.8 4.2M8.6 4.2h7.2v7.2",
  table: `<rect x="2.6" y="3.4" width="14.8" height="13.2" rx="2.6"/><path d="M2.6 7.8h14.8M2.6 12.2h14.8M8 7.8v8.8"/>`,
  picture: `<rect x="2.6" y="3.6" width="14.8" height="12.8" rx="2.6"/><circle cx="7" cy="7.8" r="1.4"/><path d="M3 14.6l4.2-3.8 2.9 2.6 2.9-3.4 4.2 4"/>`,
  talk: `<rect x="7.2" y="2.6" width="5.6" height="9" rx="2.8"/><path d="M4.4 9.4a5.6 5.6 0 0 0 11.2 0M10 15v2.6"/>`,
  insert: `<rect x="2.8" y="2.8" width="14.4" height="14.4" rx="4"/><path d="M10 6.6v6.8M6.6 10h6.8"/>`,
  ask: `<path d="M8.3 13.2A1.7 1.7 0 0 0 7.1 12L2.6 10.8a.4.4 0 0 1 0-.8l4.5-1.2a1.7 1.7 0 0 0 1.2-1.2l1.2-4.5a.4.4 0 0 1 .8 0l1.2 4.5a1.7 1.7 0 0 0 1.2 1.2l4.5 1.2a.4.4 0 0 1 0 .8L12.7 12a1.7 1.7 0 0 0-1.2 1.2l-1.2 4.5a.4.4 0 0 1-.8 0z"/><path d="M16.4 2.6v3M17.9 4.1h-3"/>`,
};
/** Kinds of arrows, as they look on the board. */
export const ARROWS: [name: string, heads: "end" | "both" | "none", style: "fill" | "dashed", drawing: string][] = [
  ["One way", "end", "fill", "M4 16h20M19 10l7 6-7 6"],
  ["Both ways", "both", "fill", "M8 16h16M20 10l7 6-7 6M12 10l-7 6 7 6"],
  ["Line", "none", "fill", "M4 16h24"],
  ["Dashed", "end", "dashed", "M4 16h4M12 16h4M20 16h4M20 10l7 6-7 6"],
];
export const arrowArt = (d: string) => `<svg class="i" viewBox="0 0 32 32" aria-hidden="true" style="stroke-width:2.4"><path d="${d}"/></svg>`;
