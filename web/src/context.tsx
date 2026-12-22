import { CircleHelp } from "lucide-react";
import { createContext, useContext, useState, type ReactNode } from "react";
import type { Overview } from "./api";
import { toast, toastError } from "./kit/feedback";
import { invoke } from "./kit/ipc";
import type { Message } from "./api";

type App = { overview: Overview | null; isAdmin: boolean; refresh: () => void; help: (key: string) => void; elevate: () => void };
export const AppContext = createContext<App>(null!);
export const useApp = () => useContext(AppContext);

export function HelpDot({ topic, className = "" }: { topic: string; className?: string }) {
  const { help } = useApp();
  return (
    <button
      type="button" title="¿Qué hace exactamente?" aria-label="¿Qué hace exactamente?"
      onClick={e => { e.preventDefault(); e.stopPropagation(); help(topic); }}
      className={`grid size-7 shrink-0 place-items-center rounded-md text-subtle transition-colors hover:bg-hover hover:text-fg ${className}`}
    >
      <CircleHelp className="size-4" />
    </button>
  );
}

/** Corre una acción marcando qué botón está ocupado y mostrando el error si falla. */
export function useBusy() {
  const [busy, setBusy] = useState<string | null>(null);
  const run = async (key: string, action: () => Promise<unknown>) => {
    setBusy(key);
    try { await action(); } catch (e) { toastError(e); } finally { setBusy(null); }
  };
  return { busy, run };
}

export async function act(cmd: string, payload?: unknown) {
  toast((await invoke<Message>(cmd, payload)).message);
}

export const openPath = (path: string) => { invoke("OpenInExplorer", { path }).catch(toastError); };
export const PathRow = ({ path, size }: { path: string; size?: ReactNode }) => (
  <div className="flex justify-between gap-4 py-1 font-mono text-[11.5px]">
    <span className="selectable min-w-0 truncate text-muted" title={path}>{path}</span>
    <span className="shrink-0 text-fg/80">{size}</span>
  </div>
);
