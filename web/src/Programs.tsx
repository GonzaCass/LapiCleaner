import { AppWindow, CircleX, TriangleAlert } from "lucide-react";
import { useState, type ReactNode } from "react";
import type { CleanLeft, CloseResult, ProgramUse } from "./api";
import { useApp } from "./context";
import { confirm } from "./kit/feedback";
import { cn, fmtBytes, plural } from "./kit/lib";
import { Button, Card } from "./kit/ui";

const WHY = {
  system: "Es parte de Windows o de un controlador", service: "Es un servicio", self: "Es este programa",
  background: "No tiene ventana: cerralo desde el programa", unknown: "No se pudo saber cuál es",
};
const what = (p: ProgramUse) => (p.files ? `${plural(p.files, "archivo", "archivos")} en uso${p.bytes ? `, ${fmtBytes(p.bytes)}` : ""}` : "Cerrado se puede compactar su base de datos");
export const namesOf = (list: ProgramUse[], picked: Set<string>) => list.filter(p => picked.has(p.id)).map(p => p.name);

/** Programas abiertos que frenan la limpieza, con un check para cerrarlos. */
export function ProgramList({ programs, picked, onChange }: { programs: ProgramUse[]; picked: Set<string>; onChange: (v: Set<string>) => void }) {
  const open = programs.filter(p => p.closable);
  const fixed = programs.filter(p => !p.closable);
  const toggle = (id: string) => { const next = new Set(picked); if (!next.delete(id)) next.add(id); onChange(next); };
  return (
    <div>
      {open.length > 0 && <ul className="divide-y">
        {open.map(p => (
          <li key={p.id}>
            <label className="flex cursor-pointer items-center gap-3 rounded-lg px-1 py-2.5 hover:bg-raised/60" title={p.exe}>
              <input type="checkbox" className="size-4 shrink-0" checked={picked.has(p.id)} onChange={() => toggle(p.id)} />
              <span className="min-w-0 flex-1 truncate text-[13.5px] font-medium">{p.name}</span>
              <span className="text-right text-[12.5px] text-muted">{what(p)}</span>
            </label>
          </li>
        ))}
      </ul>}
      {fixed.length > 0 && (
        <details className={cn("text-[12.5px] text-muted", open.length > 0 && "mt-2 border-t pt-3")}>
          <summary className="px-1 hover:text-fg">{plural(fixed.length, "programa más", "programas más")} que LapiCleaner no cierra</summary>
          <ul className="mt-2 grid gap-1.5 px-1">{fixed.map((p, i) => <li key={i} className="flex justify-between gap-4" title={p.exe}><span className="min-w-0 truncate text-fg">{p.name}</span><span className="text-right">{WHY[p.why ?? "unknown"]}. {what(p)}</span></li>)}</ul>
        </details>
      )}
    </div>
  );
}

/** La tarjeta del análisis. */
export function ProgramsCard({ programs, picked, onChange }: { programs: ProgramUse[]; picked: Set<string>; onChange: (v: Set<string>) => void }) {
  const ids = programs.filter(p => p.closable).map(p => p.id);
  if (!programs.length) return null;
  const all = ids.length > 0 && ids.every(id => picked.has(id));
  return (
    <Card title="Programas abiertos que frenan la limpieza" icon={<AppWindow />} action={ids.length > 1 && <Button size="sm" onClick={() => onChange(new Set(all ? [] : ids))}>{all ? "Desmarcar todos" : "Marcar todos"}</Button>}>
      <p className="mb-2 text-[13px] text-muted">{ids.length ? "Marcá los que querés cerrar antes de limpiar. Si no marcás ninguno, lo que estén usando queda como está." : "Lo que estén usando queda como está."}</p>
      <ProgramList programs={programs} picked={picked} onChange={onChange} />
    </Card>
  );
}

/** Lo que se cierra, para la confirmación. */
export const CloseNotice = ({ names }: { names: string[] }) => names.length > 0 && (
  <p className="mt-3 flex gap-2.5 rounded-lg bg-warn/10 p-3 text-[13px] leading-relaxed text-warn"><TriangleAlert className="mt-0.5 size-4 shrink-0" /><span>Se {names.length > 1 ? "van" : "va"} a cerrar {names.join(", ")}. Guardá antes lo que tengas sin terminar.</span></p>
);

const REASON = { waiting: "te está preguntando algo", elevated: "se abrió como administrador", refused: "no quiso cerrarse" };
export type Retry = (close: string[], force: boolean) => void;

/** Qué quedó sin borrar, por culpa de quién, y cómo terminarlo. */
export function Leftovers({ left, busy, onRetry, children }: { left: CleanLeft; busy: boolean; onRetry: Retry; children?: ReactNode }) {
  const { isAdmin, elevate } = useApp();
  const [picked, setPicked] = useState(new Set<string>());
  const stuck = (left.closed ?? []).filter((c: CloseResult) => !c.closed);
  const names = namesOf(left.programs, picked);
  const force = async () => {
    const who = stuck.filter(c => c.reason !== "elevated");
    const ok = await confirm({ title: `Forzar el cierre de ${who.map(c => c.name).join(", ")}`, ok: "Cerrar igual", danger: true, body: "Vas a perder lo que no hayas guardado en esos programas." });
    if (ok) onRetry(who.map(c => c.id), true);
  };
  return (
    <div className="grid gap-3">
      {children}
      {stuck.length > 0 && (
        <div className="flex flex-wrap items-center gap-2.5 text-[13px] text-warn"><CircleX className="size-4 shrink-0" />
          <span className="min-w-0 flex-1">Sigue abierto: {stuck.map(c => `${c.name} (${REASON[c.reason ?? "refused"]})`).join(", ")}.</span>
          {stuck.some(c => c.reason !== "elevated") && left.pending_rules.length > 0 && <Button size="sm" variant="dangerOutline" disabled={busy} onClick={force}>Forzar cierre</Button>}
        </div>
      )}
      {left.skipped_locked > 0 && (
        <div className="rounded-xl border p-3.5">
          <p className="mb-1.5 flex gap-2 text-[13px]"><TriangleAlert className="mt-0.5 size-4 shrink-0 text-warn" />{plural(left.skipped_locked, "archivo quedó sin borrar porque lo está usando", "archivos quedaron sin borrar porque los están usando")} estos programas:</p>
          <ProgramList programs={left.programs} picked={picked} onChange={setPicked} />
          {left.programs.some(p => p.closable) && (
            <div className="mt-3 flex flex-wrap items-center justify-between gap-3">
              <span className="min-w-0 flex-1 text-[12.5px] text-muted">{names.length ? "Guardá antes lo que tengas sin terminar." : "Marcá los que querés cerrar para borrar lo que faltó."}</span>
              <Button variant="primary" disabled={!names.length} busy={busy} onClick={() => onRetry([...picked], false)}>Cerrar y borrar lo que faltó</Button>
            </div>
          )}
        </div>
      )}
      {left.skipped_denied > 0 && (
        <div className="flex flex-wrap items-center gap-2.5 text-[13px] text-muted"><TriangleAlert className="size-4 shrink-0 text-warn" />
          <span className="min-w-0 flex-1">{plural(left.skipped_denied, "archivo no se borró", "archivos no se borraron")} {isAdmin ? "porque Windows los protege." : "porque hace falta ser administrador."}</span>
          {!isAdmin && <Button size="sm" onClick={elevate}>Reiniciar como admin</Button>}
        </div>
      )}
    </div>
  );
}
