import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'

export function Page({
  title,
  description,
  actions,
  children,
}: {
  title: string
  description?: ReactNode
  actions?: ReactNode
  children: ReactNode
}) {
  return (
    <div className="mx-auto flex max-w-[1400px] flex-col gap-(--gap) px-8 py-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[22px] font-semibold tracking-tight">{title}</h1>
          {description && <p className="mt-0.5 text-[13px] text-fg-3">{description}</p>}
        </div>
        {actions && <div className="flex items-center gap-2">{actions}</div>}
      </header>
      {children}
    </div>
  )
}

export function Card({
  title,
  aside,
  children,
  className,
  padded = true,
}: {
  title?: ReactNode
  aside?: ReactNode
  children: ReactNode
  className?: string
  padded?: boolean
}) {
  return (
    <section
      className={cn(
        'rounded-card border border-border bg-surface shadow-sm shadow-black/10',
        padded && 'p-(--card-pad)',
        className,
      )}
    >
      {(title || aside) && (
        <header
          className={cn(
            'mb-3 flex items-center justify-between gap-3',
            !padded && 'px-(--card-pad) pt-(--card-pad)',
          )}
        >
          {title && <h2 className="text-[13px] font-medium text-fg-2">{title}</h2>}
          {aside}
        </header>
      )}
      {children}
    </section>
  )
}

export function Stat({ label, value, sub }: { label: string; value: ReactNode; sub?: ReactNode }) {
  return (
    <Card>
      <div className="text-[12px] text-fg-3">{label}</div>
      <div className="mt-1 text-[26px] font-semibold tracking-tight">{value}</div>
      {sub && <div className="mt-1 text-[12px] text-fg-3">{sub}</div>}
    </Card>
  )
}
