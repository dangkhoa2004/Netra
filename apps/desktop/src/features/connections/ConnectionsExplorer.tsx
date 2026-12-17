import { keepPreviousData, useQuery } from '@tanstack/react-query'
import type { SortingState } from '@tanstack/react-table'
import { format } from 'date-fns'
import { Search } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { Link } from 'react-router'
import { CopyButton } from '../../components/CopyButton'
import { HostEvidence } from '../../components/HostEvidence'
import { Button } from '../../components/ui/button'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { Segmented, Select } from '../../components/ui/form'
import { ErrorState, EmptyState } from '../../components/ui/states'
import { formatEndpoint, tcpStateLabel } from '../../lib/format'
import { getConnections, type AppSummary, type ConnSort, type ConnectionRow } from '../../lib/ipc'
import type { TimeRange } from '../../lib/range'
import { dateLocale, t } from '../../lib/i18n'

const PAGE = 500
/** Collector refreshes live connections every 30 s; 45 s marks them current. */
const CURRENT_MS = 45_000

type Scope = 'all' | 'current'
type Fam = 'any' | 'v4' | 'v6'

function useDebounced<T>(v: T, ms: number): T {
  const [d, setD] = useState(v)
  useEffect(() => {
    const t = setTimeout(() => setD(v), ms)
    return () => clearTimeout(t)
  }, [v, ms])
  return d
}

/**
 * Server-side filtered/sorted/paged connection explorer. `appId` locks the
 * application filter (Application Details page).
 */
export function ConnectionsExplorer({
  range,
  rangeKey,
  live,
  appId,
  apps,
  initialSearch = '',
}: {
  range: () => TimeRange
  rangeKey: string
  live: boolean
  appId?: number
  apps?: AppSummary[]
  initialSearch?: string
}) {
  const [search, setSearch] = useState(initialSearch)
  const [scope, setScope] = useState<Scope>('all')
  const [fam, setFam] = useState<Fam>('any')
  const [app, setApp] = useState<string>('any')
  const [sorting, setSorting] = useState<SortingState>([{ id: 'last_seen', desc: true }])
  // Page size resets whenever the filters change (derived, no effect needed).
  const [paging, setPaging] = useState({ key: '', limit: PAGE })
  const q = useDebounced(search, 250)
  const sort = (sorting[0]?.id ?? 'last_seen') as ConnSort
  const desc = sorting[0]?.desc ?? true

  const filterKey = JSON.stringify([q, scope, fam, app, sort, desc, rangeKey])
  const limit = paging.key === filterKey ? paging.limit : PAGE
  const setLimit = (f: (l: number) => number) => setPaging({ key: filterKey, limit: f(limit) })

  const query = useQuery({
    queryKey: ['connections', rangeKey, appId, q, scope, fam, app, sort, desc, limit],
    queryFn: () => {
      const r = range()
      return getConnections({
        from: r.from,
        to: r.to,
        app_id: appId ?? (app === 'any' ? null : Number(app)),
        protocol: null,
        family: fam === 'any' ? null : fam,
        seen_since: scope === 'current' ? Date.now() - CURRENT_MS : null,
        search: q.trim() || null,
        sort,
        desc,
        limit,
        offset: 0,
      })
    },
    placeholderData: keepPreviousData,
    refetchInterval: live ? 10_000 : false,
  })

  const columns = useMemo<ColumnDef<ConnectionRow, unknown>[]>(() => {
    const cols: ColumnDef<ConnectionRow, unknown>[] = [
      {
        id: 'remote',
        header: t('Remote IP'),
        accessorKey: 'remote_address',
        cell: (c) => (
          <span className="group flex items-center gap-1">
            <span className="truncate font-mono text-[13px]">{c.getValue<string>()}</span>
            <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
              <CopyButton value={c.getValue<string>()} label={t('IP address')} />
            </span>
          </span>
        ),
        meta: { width: 'minmax(150px,1.3fr)' },
      },
      {
        id: 'port',
        header: t('Port'),
        accessorKey: 'remote_port',
        cell: (c) => (
          <span className="group flex items-center justify-end gap-1">
            <span className="font-mono text-[13px]">{c.getValue<number>()}</span>
            <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
              <CopyButton
                value={formatEndpoint(c.row.original.remote_address, c.row.original.remote_port)}
                label={t('endpoint')}
              />
            </span>
          </span>
        ),
        meta: { width: '96px', align: 'right' },
      },
      {
        id: 'host',
        header: t('Hostname evidence'),
        enableSorting: false,
        cell: (c) => (
          <span className="group flex min-w-0 items-center gap-1">
            <HostEvidence host={c.row.original.host} />
            {c.row.original.host && (
              <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
                <CopyButton value={c.row.original.host.hostname} label={t('hostname')} />
              </span>
            )}
          </span>
        ),
        meta: { width: 'minmax(150px,1.5fr)' },
      },
      {
        id: 'proto',
        header: t('Proto'),
        enableSorting: false,
        accessorKey: 'protocol',
        cell: (c) => <span className="uppercase text-fg-2">{c.getValue<string>()}</span>,
        meta: { width: '64px' },
      },
      {
        id: 'state',
        header: t('State'),
        accessorKey: 'state',
        cell: (c) => <span className="text-fg-2">{tcpStateLabel(c.getValue<number>())}</span>,
        meta: { width: '96px' },
      },
      {
        id: 'first_seen',
        header: t('First seen'),
        accessorKey: 'first_seen_at',
        cell: (c) => format(c.getValue<number>(), 'MMM d HH:mm:ss', { locale: dateLocale }),
        meta: { width: '124px' },
      },
      {
        id: 'last_seen',
        header: t('Last seen'),
        accessorKey: 'last_seen_at',
        cell: (c) => format(c.getValue<number>(), 'MMM d HH:mm:ss', { locale: dateLocale }),
        meta: { width: '124px' },
      },
    ]
    if (appId === undefined) {
      cols.unshift({
        id: 'app',
        header: t('Application'),
        accessorKey: 'display_name',
        cell: (c) => (
          <Link
            to={`/applications/${c.row.original.application_id}`}
            className="truncate hover:text-primary hover:underline"
          >
            {c.getValue<string>()}
          </Link>
        ),
        meta: { width: 'minmax(120px,1fr)' },
      })
    }
    return cols
  }, [appId])

  const data = query.data
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <label className="relative">
          <span className="sr-only">{t('Search connections')}</span>
          <Search size={14} className="absolute top-1/2 left-2.5 -translate-y-1/2 text-fg-3" aria-hidden />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('IP prefix, hostname prefix, port, app')}
            className="h-8 w-72 rounded-md border border-border bg-surface pr-2 pl-8 text-[14px] placeholder:text-fg-3"
          />
        </label>
        <Segmented<Scope>
          label={t('Connection scope')}
          value={scope}
          onChange={setScope}
          options={[
            { value: 'all', label: t('History') },
            { value: 'current', label: t('Open now') },
          ]}
        />
        <Segmented<Fam>
          label={t('IP version')}
          value={fam}
          onChange={setFam}
          options={[
            { value: 'any', label: t('IPv4 + IPv6') },
            { value: 'v4', label: t('IPv4') },
            { value: 'v6', label: t('IPv6') },
          ]}
        />
        {appId === undefined && apps && (
          <Select
            label={t('Application')}
            value={app}
            onChange={setApp}
            className="w-48"
            options={[
              { value: 'any', label: t('All applications') },
              ...apps
                .filter((a) => a.connections > 0)
                .map((a) => ({ value: String(a.application_id), label: a.display_name })),
            ]}
          />
        )}
        <span className="ml-auto text-[13px] text-fg-3" aria-live="polite">
          {data ? `${data.rows.length.toLocaleString()} of ${data.total.toLocaleString()}` : ''}
          {query.isFetching && ' · updating'}
        </span>
      </div>
      {query.isError && <ErrorState error={query.error} onRetry={() => void query.refetch()} />}
      {data === null && <EmptyState>{t('No data yet.')}</EmptyState>}
      {data && (
        <DataTable
          caption={t('Observed connections')}
          columns={columns}
          data={data.rows}
          height={520}
          sorting={sorting}
          onSortingChange={setSorting}
          empty={
            q || scope === 'current' || fam !== 'any' || app !== 'any'
              ? t('No connections match the filters.')
              : t('No connections in this period.')
          }
          footer={
            data.rows.length < data.total && (
              <Button
                size="sm"
                onClick={() => setLimit((l) => Math.min(l + PAGE, 1000))}
                disabled={limit >= 1000}
              >
                {limit >= 1000
                  ? t('Showing first 1,000 — refine the search')
                  : t('Load {n} more', { n: Math.min(PAGE, data.total - data.rows.length) })}
              </Button>
            )
          }
        />
      )}
      <p className="text-[12px] text-fg-3">
        TCP connections seen in 2-second snapshots; very short connections can be missed. Hostnames are DNS
        lookups observed on this PC, not proof the address served that site. Per-connection byte counts are
        not measured.
      </p>
    </div>
  )
}
