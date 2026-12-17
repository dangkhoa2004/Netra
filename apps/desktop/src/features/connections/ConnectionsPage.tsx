import { useQuery } from '@tanstack/react-query'
import { useSearchParams } from 'react-router'
import { Card, Page } from '../../components/ui/card'
import { DateRangeControl } from '../../components/ui/date-range'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { getApplications } from '../../lib/ipc'
import { ConnectionsExplorer } from './ConnectionsExplorer'

export function ConnectionsPage() {
  const { selection, setSelection, live, resolve } = usePageRange('connections')
  const key = useRangeKey(selection)
  const [params] = useSearchParams()
  const initialSearch = params.get('q') ?? ''
  const apps = useQuery({ queryKey: ['applications', key], queryFn: () => getApplications(resolve().edges) })
  return (
    <Page
      title="Connections"
      description="Remote endpoints observed per application"
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      <Card>
        <ConnectionsExplorer
          key={initialSearch}
          initialSearch={initialSearch}
          range={() => resolve().range}
          rangeKey={key}
          live={live}
          apps={apps.data ?? undefined}
        />
      </Card>
    </Page>
  )
}
