import { useQuery } from '@tanstack/react-query'
import { Maximize2, Minus, Plus, Search } from 'lucide-react'
import { useMemo, useRef, useState, type PointerEvent, type WheelEvent } from 'react'
import { Link } from 'react-router'
import { HostEvidence } from '../../components/HostEvidence'
import { Button } from '../../components/ui/button'
import { Card, Page } from '../../components/ui/card'
import { DateRangeControl } from '../../components/ui/date-range'
import { Segmented, Select } from '../../components/ui/form'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { buildGraph, neighbours, type GNode, type Graph } from '../../lib/graph'
import { getNetworkMap, type MapApp } from '../../lib/ipc'
import { t } from '../../lib/i18n'

type View = 'graph' | 'list'

function Legend() {
  return (
    <div className="flex flex-wrap gap-4 text-[13px] text-fg-3">
      <span className="flex items-center gap-1.5">
        <svg width="28" height="6" aria-hidden>
          <line x1="0" y1="3" x2="28" y2="3" stroke="var(--color-primary)" strokeWidth="2" />
        </svg>
        {t('Observed connection')}
      </span>
      <span className="flex items-center gap-1.5">
        <svg width="28" height="6" aria-hidden>
          <line x1="0" y1="3" x2="28" y2="3" stroke="var(--color-fg-2)" strokeWidth="1.5" />
        </svg>
        {t('DNS lookup by the same app')}
      </span>
      <span className="flex items-center gap-1.5">
        <svg width="28" height="6" aria-hidden>
          <line
            x1="0"
            y1="3"
            x2="28"
            y2="3"
            stroke="var(--color-fg-3)"
            strokeWidth="1.5"
            strokeDasharray="4 3"
          />
        </svg>
        {t('DNS lookup by another process (inferred)')}
      </span>
    </div>
  )
}

function GraphView({
  g,
  onSelect,
  selected,
}: {
  g: Graph
  onSelect: (n: GNode | null) => void
  selected: GNode | null
}) {
  const [vb, setVb] = useState({ x: 0, y: 0, w: g.width, h: Math.min(g.height, 900) })
  const [hover, setHover] = useState<string | null>(null)
  const drag = useRef<{ x: number; y: number; vx: number; vy: number } | null>(null)
  const svgRef = useRef<SVGSVGElement>(null)
  const focus = hover ?? selected?.id ?? null
  const lit = useMemo(() => (focus ? neighbours(g, focus) : null), [g, focus])
  const byId = useMemo(() => new Map(g.nodes.map((n) => [n.id, n])), [g])

  const zoom = (factor: number, cx = vb.x + vb.w / 2, cy = vb.y + vb.h / 2) =>
    setVb((v) => {
      const w = Math.min(Math.max(v.w * factor, 200), g.width * 3)
      const h = (v.h * w) / v.w
      return { x: cx - ((cx - v.x) * w) / v.w, y: cy - ((cy - v.y) * h) / v.h, w, h }
    })
  const onWheel = (e: WheelEvent<SVGSVGElement>) => {
    const r = svgRef.current?.getBoundingClientRect()
    if (!r) return
    zoom(
      e.deltaY > 0 ? 1.15 : 1 / 1.15,
      vb.x + ((e.clientX - r.left) / r.width) * vb.w,
      vb.y + ((e.clientY - r.top) / r.height) * vb.h,
    )
  }
  const onDown = (e: PointerEvent<SVGSVGElement>) => {
    if ((e.target as Element).closest('[data-node]')) return
    drag.current = { x: e.clientX, y: e.clientY, vx: vb.x, vy: vb.y }
    e.currentTarget.setPointerCapture(e.pointerId)
  }
  const onMove = (e: PointerEvent<SVGSVGElement>) => {
    const d = drag.current
    if (!d) return
    const r = svgRef.current?.getBoundingClientRect()
    if (!r) return
    setVb((v) => ({
      ...v,
      x: d.vx - ((e.clientX - d.x) / r.width) * v.w,
      y: d.vy - ((e.clientY - d.y) / r.height) * v.h,
    }))
  }

  return (
    <div className="relative">
      <div className="absolute top-2 right-2 z-10 flex gap-1">
        <Button size="icon-sm" aria-label={t('Zoom in')} onClick={() => zoom(1 / 1.3)}>
          <Plus size={14} />
        </Button>
        <Button size="icon-sm" aria-label={t('Zoom out')} onClick={() => zoom(1.3)}>
          <Minus size={14} />
        </Button>
        <Button
          size="icon-sm"
          aria-label={t('Fit')}
          onClick={() => setVb({ x: 0, y: 0, w: g.width, h: Math.min(g.height, 900) })}
        >
          <Maximize2 size={14} />
        </Button>
      </div>
      <svg
        ref={svgRef}
        viewBox={`${vb.x} ${vb.y} ${vb.w} ${vb.h}`}
        className="h-[620px] w-full cursor-grab touch-none rounded-md bg-bg/40 active:cursor-grabbing"
        onWheel={onWheel}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={() => (drag.current = null)}
        onClick={(e) => !(e.target as Element).closest('[data-node]') && onSelect(null)}
        role="img"
        aria-label={`Network map: ${g.nodes.filter((n) => n.kind === 'app').length} applications and ${g.nodes.filter((n) => n.kind === 'ip').length} remote addresses. Use the List view for a text version.`}
      >
        <g>
          {g.edges.map((e, i) => {
            const a = byId.get(e.from)
            const b = byId.get(e.to)
            if (!a || !b) return null
            const on = !lit || (lit.has(e.from) && lit.has(e.to))
            const mx = (a.x + b.x) / 2
            return (
              <path
                key={i}
                d={`M${a.x + 6},${a.y} C${mx},${a.y} ${mx},${b.y} ${b.x - 6},${b.y}`}
                fill="none"
                stroke={
                  e.kind === 'conn'
                    ? 'var(--color-primary)'
                    : e.kind === 'dns_same'
                      ? 'var(--color-fg-2)'
                      : 'var(--color-fg-3)'
                }
                strokeWidth={e.kind === 'conn' ? Math.min(1 + Math.log2(e.weight + 1), 4) : 1.2}
                strokeDasharray={e.kind === 'dns_other' ? '4 3' : undefined}
                opacity={on ? 0.75 : 0.08}
              />
            )
          })}
        </g>
        <g fontSize="12" fontFamily="var(--font-sans)">
          {g.nodes.map((n) => {
            const on = !lit || lit.has(n.id)
            const anchor = n.kind === 'app' ? 'end' : 'start'
            return (
              <g
                key={n.id}
                data-node
                transform={`translate(${n.x},${n.y})`}
                opacity={on ? 1 : 0.2}
                className="cursor-pointer"
                onPointerEnter={() => setHover(n.id)}
                onPointerLeave={() => setHover(null)}
                onClick={() => onSelect(n)}
              >
                {n.kind === 'app' ? (
                  <rect x={-6} y={-6} width={12} height={12} rx={3} fill="var(--color-primary)" />
                ) : n.kind === 'ip' ? (
                  <circle r={5} fill="var(--color-surface)" stroke="var(--color-primary)" strokeWidth={1.5} />
                ) : (
                  <circle r={4} fill="var(--color-fg-3)" />
                )}
                <text
                  x={n.kind === 'app' ? -12 : 10}
                  y={4}
                  textAnchor={anchor}
                  fill={
                    selected?.id === n.id
                      ? 'var(--color-primary)'
                      : n.kind === 'host'
                        ? 'var(--color-fg-2)'
                        : 'var(--color-fg)'
                  }
                  fontFamily={n.kind === 'ip' ? 'var(--font-mono)' : undefined}
                  fontSize={n.kind === 'ip' ? 11 : 12}
                >
                  {n.label.length > 42 ? `${n.label.slice(0, 40)}…` : n.label}
                </text>
              </g>
            )
          })}
        </g>
      </svg>
    </div>
  )
}

function Details({ node, apps }: { node: GNode | null; apps: MapApp[] }) {
  if (!node)
    return (
      <p className="text-[14px] text-fg-3">
        Hover to highlight relationships; click a node for details. Drag to pan, scroll to zoom.
      </p>
    )
  if (node.kind === 'app') {
    const a = apps.find((x) => x.application_id === node.appId)
    return (
      <div className="text-[14px]">
        <div className="font-medium">{node.label}</div>
        <div className="text-fg-3">
          {a?.connections} connections · {a?.destinations.length} addresses shown
        </div>
        <Link to={`/applications/${node.appId}`} className="text-primary hover:underline">
          {t('Open application details')}
        </Link>
      </div>
    )
  }
  if (node.kind === 'ip') {
    const users = apps.flatMap((a) =>
      a.destinations.filter((d) => d.remote_address === node.label).map((d) => ({ a, d })),
    )
    return (
      <div className="flex flex-col gap-1 text-[14px]">
        <div className="font-mono">{node.label}</div>
        {users.map(({ a, d }) => (
          <div key={a.application_id} className="flex flex-col">
            <span>
              {a.display_name} · ports {d.ports.join(', ')} · {d.connections} connections
            </span>
            {d.host && <HostEvidence host={d.host} />}
          </div>
        ))}
      </div>
    )
  }
  return (
    <div className="text-[14px]">
      <div className="font-medium">{node.label}</div>
      <p className="text-fg-3">
        {t(
          t(
            t(
              'Host name from DNS lookups observed on this PC. It indicates which name resolved to these addresses, not proof of what content was accessed.',
            ),
          ),
        )}
      </p>
    </div>
  )
}

function ListView({ apps }: { apps: MapApp[] }) {
  return (
    <ul className="flex flex-col gap-3 text-[14px]">
      {apps.map((a) => (
        <li key={a.application_id}>
          <Link to={`/applications/${a.application_id}`} className="font-medium hover:text-primary">
            {a.display_name}
          </Link>
          <ul className="mt-1 ml-4 flex flex-col gap-0.5">
            {a.destinations.map((d) => (
              <li key={d.remote_address} className="flex flex-wrap gap-x-3">
                <span className="font-mono text-[13px]">{d.remote_address}</span>
                <span className="text-fg-3">
                  ports {d.ports.join(', ')} · {d.connections}×
                </span>
                {d.host && (
                  <span className="text-fg-2">
                    {d.host.hostname} ({d.host.same_app ? t('DNS by this app') : t('DNS by another process')})
                  </span>
                )}
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  )
}

export function NetworkMapPage() {
  const { selection, setSelection, live, resolve } = usePageRange('map')
  const key = useRangeKey(selection)
  const [maxApps, setMaxApps] = useState('15')
  const [maxDest, setMaxDest] = useState('12')
  const [filter, setFilter] = useState('')
  const [view, setView] = useState<View>('graph')
  const [selected, setSelected] = useState<GNode | null>(null)
  const q = useQuery({
    queryKey: ['map', key, maxApps, maxDest],
    queryFn: () => {
      const r = resolve().range
      return getNetworkMap(r.from, r.to, Number(maxApps), Number(maxDest))
    },
    refetchInterval: live ? 30_000 : false,
  })
  const apps = useMemo(() => {
    const f = filter.trim().toLowerCase()
    return (q.data ?? []).filter(
      (a) =>
        !f ||
        a.display_name.toLowerCase().includes(f) ||
        a.destinations.some((d) => d.remote_address.startsWith(f) || d.host?.hostname.includes(f)),
    )
  }, [q.data, filter])
  const graph = useMemo(() => buildGraph(apps), [apps])

  return (
    <Page
      title={t('Network Map')}
      description={t('Which applications were observed connecting to which addresses')}
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      <Card
        aside={
          <div className="flex flex-wrap items-center gap-2">
            <label className="relative">
              <span className="sr-only">{t('Filter map')}</span>
              <Search
                size={14}
                className="absolute top-1/2 left-2.5 -translate-y-1/2 text-fg-3"
                aria-hidden
              />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder={t('App, IP or host')}
                className="h-8 w-48 rounded-md border border-border bg-surface pr-2 pl-8 text-[14px] placeholder:text-fg-3"
              />
            </label>
            <Select
              label={t('Applications')}
              value={maxApps}
              onChange={setMaxApps}
              className="w-28"
              options={['10', '15', '25', '40'].map((v) => ({ value: v, label: `${v} apps` }))}
            />
            <Select
              label={t('Addresses per app')}
              value={maxDest}
              onChange={setMaxDest}
              className="w-32"
              options={['6', '12', '20', '30'].map((v) => ({ value: v, label: `${v} per app` }))}
            />
            <Segmented<View>
              label={t('View')}
              value={view}
              onChange={setView}
              options={[
                { value: 'graph', label: t('Graph') },
                { value: 'list', label: t('List') },
              ]}
            />
          </div>
        }
        title={<Legend />}
      >
        {q.isPending && <LoadingState rows={1} />}
        {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
        {q.data !== undefined && apps.length === 0 && (
          <EmptyState>No connections in this period{filter ? ' match the filter' : ''}.</EmptyState>
        )}
        {apps.length > 0 &&
          (view === 'graph' ? (
            <div className="grid grid-cols-1 gap-3 xl:grid-cols-[1fr_280px]">
              <GraphView
                key={key + maxApps + maxDest + filter}
                g={graph}
                selected={selected}
                onSelect={setSelected}
              />
              <div className="rounded-md border border-border p-3">
                <Details node={selected} apps={apps} />
              </div>
            </div>
          ) : (
            <ListView apps={apps} />
          ))}
      </Card>
    </Page>
  )
}
