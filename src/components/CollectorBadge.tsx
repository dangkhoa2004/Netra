import { Pause, Play } from 'lucide-react'
import { useCollectorControl, useCollectorStatus } from '../hooks/useCollector'
import { Button } from './ui/button'
import { Tooltip } from './ui/tooltip'
import type { MonitorState } from '../lib/ipc'
import { t } from '../lib/i18n'

/* Status uses text + shape + color, never color alone. */
const META: Record<MonitorState | 'unknown', { label: string; dot: string; hint: string }> = {
  active: { label: t('Active'), dot: 'bg-success', hint: t('All monitoring sources are running.') },
  paused: { label: t('Paused'), dot: 'bg-fg-3', hint: t('Nothing is being recorded.') },
  degraded: { label: t('Degraded'), dot: 'bg-warning', hint: t('Some sources are unavailable.') },
  permission_required: {
    label: t('Permission required'),
    dot: 'bg-warning',
    hint: t('Usage and connections are recorded. Per-app traffic and DNS evidence need ETW permission.'),
  },
  error: {
    label: t('Error'),
    dot: 'bg-danger',
    hint: t('The collector cannot write data. See Diagnostics.'),
  },
  not_running: {
    label: t('Not running'),
    dot: 'border border-fg-3',
    hint: t('The collector is not running.'),
  },
  unknown: { label: t('Checking…'), dot: 'border border-fg-3', hint: '' },
}

export function CollectorBadge({ compact }: { compact: boolean }) {
  const status = useCollectorStatus()
  const { pauseResume, start } = useCollectorControl()
  const state: MonitorState | 'unknown' = status.data?.state ?? 'unknown'
  const m = META[state]
  const busy = pauseResume.isPending || start.isPending

  return (
    <div className="rounded-lg bg-elevated/50 px-3 py-2">
      <div className="flex items-center gap-2" role="status" aria-live="polite">
        <span className={`size-2 shrink-0 rounded-full ${m.dot}`} aria-hidden />
        {!compact && (
          <div className="min-w-0 flex-1">
            <div className="text-[12px] uppercase tracking-wide text-fg-3">{t('Monitoring')}</div>
            <Tooltip content={m.hint} side="right">
              <div tabIndex={0} className="truncate text-[14px]">
                {m.label}
              </div>
            </Tooltip>
          </div>
        )}
        {compact && <span className="sr-only">Monitoring: {m.label}</span>}
        {!compact && state === 'not_running' && (
          <Button size="sm" variant="subtle" disabled={busy} onClick={() => start.mutate()}>
            {t('Start')}
          </Button>
        )}
        {!compact && state !== 'not_running' && state !== 'unknown' && (
          <Tooltip content={state === 'paused' ? t('Resume monitoring') : t('Pause monitoring')}>
            <Button
              size="icon-sm"
              variant="ghost"
              disabled={busy}
              onClick={() => pauseResume.mutate(state === 'paused' ? 'resume' : 'pause')}
              aria-label={state === 'paused' ? t('Resume monitoring') : t('Pause monitoring')}
            >
              {state === 'paused' ? <Play size={14} /> : <Pause size={14} />}
            </Button>
          </Tooltip>
        )}
      </div>
      {!compact && (start.error || pauseResume.error) && (
        <p className="mt-1 text-[13px] text-danger">{(start.error ?? pauseResume.error)?.message}</p>
      )}
    </div>
  )
}
