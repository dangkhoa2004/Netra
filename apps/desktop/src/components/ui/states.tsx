import { AlertTriangle, Inbox } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'
import { Button } from './button'
import { t } from '../../lib/i18n'

export function EmptyState({ children, icon = true }: { children: ReactNode; icon?: boolean }) {
  return (
    <div className="flex flex-col items-center gap-2 py-8 text-center text-[14px] text-fg-3">
      {icon && <Inbox size={20} aria-hidden />}
      <div>{children}</div>
    </div>
  )
}

export function ErrorState({ error, onRetry }: { error: Error; onRetry?: () => void }) {
  return (
    <div role="alert" className="flex items-start gap-3 rounded-card border border-danger/40 bg-danger/5 p-4">
      <AlertTriangle size={18} className="mt-0.5 shrink-0 text-danger" aria-hidden />
      <div className="flex-1">
        <p className="text-[14px] font-medium text-danger">{t('Could not load data')}</p>
        <p className="mt-0.5 text-[14px] text-fg-2">{error.message}</p>
      </div>
      {onRetry && (
        <Button size="sm" onClick={onRetry}>
          {t('Retry')}
        </Button>
      )}
    </div>
  )
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cn('animate-pulse rounded-md bg-elevated', className)} aria-hidden />
}

/** Placeholder grid while a page loads; announced once to screen readers. */
export function LoadingState({ rows = 3 }: { rows?: number }) {
  return (
    <div className="flex flex-col gap-(--gap)" role="status" aria-label={t('Loading')}>
      <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
        {Array.from({ length: 4 }, (_, i) => (
          <Skeleton key={i} className="h-24" />
        ))}
      </div>
      {Array.from({ length: rows }, (_, i) => (
        <Skeleton key={i} className="h-40" />
      ))}
    </div>
  )
}
