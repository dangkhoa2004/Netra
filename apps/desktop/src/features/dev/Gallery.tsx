/* DEV-ONLY component gallery. Routed only when import.meta.env.DEV, so it and
   its sample data are not part of production builds. */
import { Trash2 } from 'lucide-react'
import { useState } from 'react'
import { Badge, EvidenceBadge } from '../../components/ui/badge'
import { Button } from '../../components/ui/button'
import { Card, Page, Stat } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { DateRangeControl } from '../../components/ui/date-range'
import { ConfirmDialog } from '../../components/ui/dialog'
import { Segmented, Select, Switch, TabPanel, Tabs } from '../../components/ui/form'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { Tooltip } from '../../components/ui/tooltip'
import { formatBytes } from '../../lib/format'
import type { RangeSelection } from '../../lib/range'
import { useUi, type Density, type ThemePref } from '../../stores/ui'

interface Row {
  id: number
  app: string
  bytes: number
}
const SAMPLE: Row[] = Array.from({ length: 20_000 }, (_, i) => ({
  id: i,
  app: `sample-app-${i % 37}`,
  bytes: (i * 7919) % 50_000_000,
}))
const COLS: ColumnDef<Row, unknown>[] = [
  { id: 'id', header: '#', accessorKey: 'id', meta: { width: '80px' } },
  { id: 'app', header: 'App', accessorKey: 'app' },
  {
    id: 'bytes',
    header: 'Bytes',
    accessorKey: 'bytes',
    cell: (c) => formatBytes(c.getValue<number>()),
    meta: { align: 'right', width: '140px' },
  },
]

export function Gallery() {
  const { theme, setTheme, density, setDensity } = useUi()
  const [range, setRange] = useState<RangeSelection>({ kind: 'preset', preset: 'today' })
  const [tab, setTab] = useState<'a' | 'b'>('a')
  const [on, setOn] = useState(true)
  const [confirmed, setConfirmed] = useState(0)
  return (
    <Page
      title="Design system"
      description="Dev-only gallery · sample data"
      actions={
        <>
          <Segmented<ThemePref>
            label="Theme"
            value={theme}
            onChange={setTheme}
            options={[
              { value: 'dark', label: 'Dark' },
              { value: 'light', label: 'Light' },
              { value: 'system', label: 'System' },
            ]}
          />
          <Select<Density>
            label="Density"
            value={density}
            onChange={setDensity}
            options={[
              { value: 'comfortable', label: 'Comfortable' },
              { value: 'compact', label: 'Compact' },
            ]}
          />
        </>
      }
    >
      <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
        <Stat label="Screen time" value="6h 24m" sub="sample" />
        <Stat label="Download" value={formatBytes(12.8 * 1024 ** 3)} sub="sample" />
        <Stat label="Active apps" value={14} />
        <Stat label="Connections" value={312} />
      </div>
      <Card title="Buttons, badges, tooltip, dialog">
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary">Primary</Button>
          <Button>Secondary</Button>
          <Button variant="ghost">Ghost</Button>
          <Button variant="subtle">Subtle</Button>
          <Button variant="danger">Danger</Button>
          <Button disabled>Disabled</Button>
          <Tooltip content="Tooltips work on hover and keyboard focus.">
            <Button variant="ghost">Hover me</Button>
          </Tooltip>
          <ConfirmDialog
            trigger={
              <Button variant="danger">
                <Trash2 size={14} /> Clear history…
              </Button>
            }
            title="Clear connection history?"
            description="Deletes all stored connections. This cannot be undone."
            confirmLabel="Clear history"
            destructive
            onConfirm={() => setConfirmed((n) => n + 1)}
          />
          <span className="text-[13px] text-fg-3">confirmed {confirmed}×</span>
        </div>
        <div className="mt-3 flex flex-wrap gap-2">
          <Badge>Neutral</Badge>
          <Badge tone="info">Info</Badge>
          <Badge tone="success" dot>
            Active
          </Badge>
          <Badge tone="warning" dot>
            Permission required
          </Badge>
          <Badge tone="danger" dot>
            Error
          </Badge>
          <EvidenceBadge kind="exact" />
          <EvidenceBadge kind="estimated" />
          <EvidenceBadge kind="inferred" />
          <EvidenceBadge kind="unavailable" />
        </div>
      </Card>
      <Card title="Date range, tabs, switch">
        <DateRangeControl value={range} onChange={setRange} />
        <div className="mt-4">
          <Tabs
            value={tab}
            onChange={setTab}
            tabs={[
              { value: 'a', label: 'Usage' },
              { value: 'b', label: 'Network' },
            ]}
          >
            <TabPanel value="a">
              <Switch
                checked={on}
                onChange={setOn}
                label="Idle detection"
                description="Stop counting after 5 minutes without input."
              />
            </TabPanel>
            <TabPanel value="b">
              <p className="text-fg-2">Second tab.</p>
            </TabPanel>
          </Tabs>
        </div>
      </Card>
      <Card title={`Virtualized table · ${SAMPLE.length.toLocaleString()} sample rows`}>
        <DataTable
          caption="Sample rows"
          columns={COLS}
          data={SAMPLE}
          height={300}
          onRowClick={() => undefined}
        />
      </Card>
      <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-2">
        <Card title="Empty state">
          <EmptyState>No connections in this period.</EmptyState>
        </Card>
        <ErrorState error={new Error('database is locked')} onRetry={() => undefined} />
      </div>
      <LoadingState rows={1} />
    </Page>
  )
}
