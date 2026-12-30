import type { ReactNode } from "react";

export function Page({ title, intro, action, children }: { title: string; intro?: ReactNode; action?: ReactNode; children: ReactNode }) {
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto max-w-[46rem] px-6 pt-8 pb-12">
        <header className="mb-6 flex items-start justify-between gap-6">
          <div>
            <h1 className="text-title font-semibold">{title}</h1>
            {intro && <p className="mt-1 max-w-prose text-muted">{intro}</p>}
          </div>
          {action}
        </header>
        {children}
      </div>
    </div>
  );
}
