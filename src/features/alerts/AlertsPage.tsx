import { useMutation, useQueryClient } from '@tanstack/react-query'
import { format, formatDistanceToNowStrict } from 'date-fns'
import { Activity, AppWindow, Bell, Clock, Globe, Settings2 } from 'lucide-react'
import { Link } from 'react-router'
import { Badge } from '../../components/ui/badge'
import { Button } from '../../components/ui/button'
import { Card, Page } from '../../components/ui/card'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { useAlerts } from '../../hooks/useAlerts'
import { markAlertsRead, type Alert } from '../../lib/ipc'
import { dateLocale, t } from '../../lib/i18n'

const ICON: Record<string, typeof Bell> = {
  network_spike: Activity,
  background_network: AppWindow,
  new_destination: Globe,
  usage_threshold: Clock,
}

function Row({ a }: { a: Alert }) {
  const Icon = ICON[a.kind] ?? Bell
  return (
    <li className="flex gap-3 py-3">
      <Icon size={18} className={a.read_at ? 'mt-0.5 text-fg-3' : 'mt-0.5 text-primary'} aria-hidden />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[14px] font-medium">{a.title}</span>
          {!a.read_at && <Badge tone="info">{t('New')}</Badge>}
          {a.application_id !== null && a.display_name && (
            <Link
              to={`/applications/${a.application_id}`}
              className="text-[13px] text-fg-2 hover:text-primary"
            >
              {a.display_name}
            </Link>
          )}
        </div>
        <p className="mt-0.5 text-[14px] text-fg-2">{a.detail}</p>
      </div>
      <time
        dateTime={new Date(a.created_at).toISOString()}
        title={format(a.created_at, 'PPpp', { locale: dateLocale })}
        className="shrink-0 text-[13px] text-fg-3"
      >
        {formatDistanceToNowStrict(a.created_at, { addSuffix: true, locale: dateLocale })}
      </time>
    </li>
  )
}

export function AlertsPage() {
  const qc = useQueryClient()
  const q = useAlerts()
  const mark = useMutation({
    mutationFn: markAlertsRead,
    onSettled: () => void qc.invalidateQueries({ queryKey: ['alerts'] }),
  })
  return (
    <Page
      title={t('Alerts')}
      description={t('Local notices based on your thresholds. They describe behaviour, not threats.')}
      actions={
        <>
          <Link
            to="/settings"
            className="inline-flex items-center gap-1.5 text-[14px] text-fg-2 hover:text-fg"
          >
            <Settings2 size={14} aria-hidden /> {t('Alert settings')}
          </Link>
          <Button size="sm" disabled={!q.data?.unread || mark.isPending} onClick={() => mark.mutate()}>
            {t('Mark all read')}
          </Button>
        </>
      }
    >
      {q.isPending && <LoadingState rows={1} />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {mark.isError && <ErrorState error={mark.error} />}
      {q.data === null && <EmptyState>{t('No data yet.')}</EmptyState>}
      {q.data && (
        <Card title={`${q.data.alerts.length} alerts · ${q.data.unread} unread`}>
          {q.data.alerts.length === 0 ? (
            <EmptyState>{t('No alerts. Thresholds can be changed in Settings → Alerts.')}</EmptyState>
          ) : (
            <ul className="divide-y divide-border">
              {q.data.alerts.map((a) => (
                <Row key={a.id} a={a} />
              ))}
            </ul>
          )}
        </Card>
      )}
    </Page>
  )
}
