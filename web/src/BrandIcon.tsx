// La escoba pixel-art del ícono de la app (misma grilla que build.rs).
const GRID = [
  "..bbbbbbbbbbbb..", ".b............b.", "b...s......hh..b", "b..sWs....hCh..b", "b...s....hCh...b", "b.......hCh....b", "b......mPm.....b", "b.....mPPm..c..b",
  "b....yyPm..cWc.b", "b...yGyGy...c..b", "b..yGyGyy......b", "b.yGyGyGy......b", "b.yGy.yG...s...b", "b..y..y...sWs..b", ".b.........s..b.", "..bbbbbbbbbbbb..",
];
const COLORS: Record<string, string> = { b: "#00e5ff", h: "#7c3aed", C: "#38bdf8", m: "#db2777", P: "#f472b6", y: "#f59e0b", G: "#fde047", s: "#10b981", c: "#00e5ff", W: "#fff" };

export const BrandIcon = ({ className }: { className?: string }) => (
  <svg viewBox="0 0 16 16" shapeRendering="crispEdges" className={className} aria-hidden>
    <path d="M2 0h12v1h1v1h1v12h-1v1h-1v1H2v-1H1v-1H0V2h1V1h1z" fill="#0a0c16" />
    {GRID.flatMap((row, y) => [...row].map((c, x) => COLORS[c] && <rect key={`${x}-${y}`} x={x} y={y} width="1" height="1" fill={COLORS[c]} />))}
  </svg>
);
