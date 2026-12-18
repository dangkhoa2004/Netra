import { cva, type VariantProps } from 'class-variance-authority'
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { t } from '../../lib/i18n'

const badge = cva('inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-[12px] font-medium', {
  variants: {
    tone: {
      neutral: 'bg-elevated text-fg-2',
      info: 'bg-primary/12 text-primary',
      success: 'bg-success/12 text-success',
      warning: 'bg-warning/12 text-warning',
      danger: 'bg-danger/12 text-danger',
    },
  },
  defaultVariants: { tone: 'neutral' },
})

/** Status is always text + optional dot shape, never color alone. */
export function Badge({
  tone,
  dot = false,
  className,
  children,
}: VariantProps<typeof badge> & { dot?: boolean; className?: string; children: ReactNode }) {
  return (
    <span className={cn(badge({ tone }), className)}>
      {dot && <span className="size-1.5 rounded-full bg-current" aria-hidden />}
      {children}
    </span>
  )
}

/** Evidence-strength label for measurements (exact / estimated / unavailable). */
export function EvidenceBadge({ kind }: { kind: 'exact' | 'estimated' | 'inferred' | 'unavailable' }) {
  const map = {
    exact: { tone: 'success', label: t('Measured') },
    estimated: { tone: 'warning', label: t('Estimated') },
    inferred: { tone: 'neutral', label: t('Inferred') },
    unavailable: { tone: 'neutral', label: t('Not measured') },
  } as const
  const m = map[kind]
  return <Badge tone={m.tone}>{m.label}</Badge>
}
