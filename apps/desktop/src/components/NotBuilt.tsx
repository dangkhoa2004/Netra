import { Construction } from 'lucide-react'
import { Page } from './ui/card'

/** Honest marker for screens not implemented yet — no mock data. */
export function NotBuilt({ title, phase }: { title: string; phase: number }) {
  return (
    <Page title={title}>
      <div className="flex flex-col items-center gap-3 rounded-card border border-dashed border-border py-20 text-center">
        <Construction className="text-fg-3" aria-hidden />
        <p className="text-fg-2">This screen is not built yet.</p>
        <p className="text-[12px] text-fg-3">Planned for development phase {phase}. See docs/PROGRESS.md.</p>
      </div>
    </Page>
  )
}
