import { useQuery } from '@tanstack/react-query'
import { Page } from '../../components/ui/card'
import { DateRangeControl } from '../../components/ui/date-range'
import { ErrorState, LoadingState } from '../../components/ui/states'
import { useCollectorStatus } from '../../hooks/useCollector'
import { getOverview } from '../../lib/ipc'
import { bucketFor, isLiveRange, resolveSelection } from '../../lib/range'
import { useUi } from '../../stores/ui'
import { AccuracyNotice } from './AccuracyNotice'
import { LivePanel } from './LivePanel'
import { MetricCards } from './MetricCards'
import { NetworkChart } from './NetworkChart'
import { RecentConnections } from './RecentConnections'
import { TopApps, TopNetworkApps } from './TopLists'
import { UsageTimeline } from './UsageTimeline'
import { t } from '../../lib/i18n'

export function OverviewPage() {
  const selection = useUi((s) => s.overviewRange)
  const setSelection = useUi((s) => s.setOverviewRange)
  const status = useCollectorStatus()
  const live = isLiveRange(selection)
  const query = useQuery({
    queryKey: ['overview', selection],
    // Range is recomputed on every fetch so "today" keeps advancing.
    queryFn: () => {
      const r = resolveSelection(selection)
      return getOverview(r, bucketFor(r)).then((data) => ({ data, range: r }))
    },
    refetchInterval: live ? 10_000 : false,
  })

  return (
    <Page
      title={t('Overview')}
      description={t('What happened on this computer')}
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      <AccuracyNotice status={status.data} />
      {query.isPending && <LoadingState />}
      {query.isError && <ErrorState error={query.error} onRetry={() => void query.refetch()} />}
      {query.data && !query.data.data.db_available && (
        <div className="glass rounded-card p-6 text-fg-2">
          {t('No data yet. Start the collector from the sidebar; activity appears here within a few seconds.')}
        </div>
      )}
      {query.data && query.data.data.db_available && (
        <>
          <MetricCards data={query.data.data} networkCapability={status.data?.capabilities?.network_bytes} />
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-3">
            <TopApps apps={query.data.data.apps} />
            <TopNetworkApps
              apps={query.data.data.network_apps}
              capability={status.data?.capabilities?.network_bytes}
            />
            {live ? (
              <LivePanel />
            ) : (
              <RecentConnections rows={query.data.data.recent_connections.slice(0, 6)} compact />
            )}
          </div>
          <UsageTimeline sessions={query.data.data.sessions} range={query.data.range} />
          <NetworkChart points={query.data.data.network_series} range={query.data.range} />
          <RecentConnections rows={query.data.data.recent_connections} />
        </>
      )}
    </Page>
  )
}
