import {
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type SortingState,
} from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { ArrowDown, ArrowUp } from 'lucide-react'
import { useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { useUi } from '../../stores/ui'
import { cn } from '../../lib/cn'
import { EmptyState } from './states'
import { t } from '../../lib/i18n'

export type { ColumnDef }

declare module '@tanstack/react-table' {
  // eslint-disable-next-line @typescript-eslint/no-unused-vars
  interface ColumnMeta<TData, TValue> {
    align?: 'left' | 'right'
    width?: string
  }
}

/**
 * Virtualized, sortable table: only visible rows are rendered, so 100k rows
 * stay smooth. Rows are keyboard-focusable; Enter activates `onRowClick`.
 * Data arrives pre-filtered from the backend (never the whole DB).
 */
export function DataTable<T>({
  columns,
  data,
  height = 420,
  onRowClick,
  empty = t('No rows.'),
  initialSort = [],
  caption,
  sorting: controlledSorting,
  onSortingChange,
  footer,
}: {
  columns: ColumnDef<T, unknown>[]
  data: T[]
  height?: number
  onRowClick?: (row: T) => void
  empty?: ReactNode
  initialSort?: SortingState
  caption: string
  /** Controlled + server-side sorting: rows arrive already sorted. */
  sorting?: SortingState
  onSortingChange?: (s: SortingState) => void
  footer?: ReactNode
}) {
  const [localSorting, setLocalSorting] = useState<SortingState>(initialSort)
  const manual = controlledSorting !== undefined
  const sorting = controlledSorting ?? localSorting
  const density = useUi((s) => s.density)
  const rowHeight = density === 'compact' ? 30 : 38
  // React Compiler is not used in this project; TanStack Table's mutable
  // instance is the expected pattern here.
  // oxlint-disable-next-line react/incompatible-library
  const table = useReactTable({
    data,
    columns,
    state: { sorting },
    manualSorting: manual,
    enableSortingRemoval: false,
    onSortingChange: (updater) => {
      const next = typeof updater === 'function' ? updater(sorting) : updater
      if (manual) onSortingChange?.(next)
      else setLocalSorting(next)
    },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
  })
  const rows = table.getRowModel().rows
  const scrollRef = useRef<HTMLDivElement>(null)
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 12,
  })
  const items = virtual.getVirtualItems()
  const padTop = items[0]?.start ?? 0
  const padBottom = virtual.getTotalSize() - (items.at(-1)?.end ?? 0)
  const template = columns.map((c) => c.meta?.width ?? 'minmax(0,1fr)').join(' ')

  const onKey = (e: KeyboardEvent<HTMLDivElement>, row: T) => {
    if (onRowClick && (e.key === 'Enter' || e.key === ' ')) {
      e.preventDefault()
      onRowClick(row)
    }
  }

  if (data.length === 0) return <EmptyState>{empty}</EmptyState>

  return (
    <div role="table" aria-label={caption} aria-rowcount={rows.length + 1} className="text-[14px]">
      <div role="rowgroup">
        {table.getHeaderGroups().map((hg) => (
          <div
            role="row"
            key={hg.id}
            className="grid border-b border-border text-[12px] text-fg-3"
            style={{ gridTemplateColumns: template }}
          >
            {hg.headers.map((h) => {
              const sorted = h.column.getIsSorted()
              const canSort = h.column.getCanSort()
              return (
                <div
                  role="columnheader"
                  key={h.id}
                  aria-sort={sorted === 'asc' ? 'ascending' : sorted === 'desc' ? 'descending' : 'none'}
                  className={cn('px-2 py-2', h.column.columnDef.meta?.align === 'right' && 'text-right')}
                >
                  {canSort ? (
                    <button
                      type="button"
                      onClick={h.column.getToggleSortingHandler()}
                      className={cn(
                        'inline-flex items-center gap-1 hover:text-fg',
                        h.column.columnDef.meta?.align === 'right' && 'flex-row-reverse',
                      )}
                    >
                      {flexRender(h.column.columnDef.header, h.getContext())}
                      {sorted === 'asc' && <ArrowUp size={12} aria-hidden />}
                      {sorted === 'desc' && <ArrowDown size={12} aria-hidden />}
                    </button>
                  ) : (
                    flexRender(h.column.columnDef.header, h.getContext())
                  )}
                </div>
              )
            })}
          </div>
        ))}
      </div>
      <div ref={scrollRef} role="rowgroup" className="overflow-y-auto" style={{ maxHeight: height }}>
        <div style={{ paddingTop: padTop, paddingBottom: padBottom }}>
          {items.map((vi) => {
            const row = rows[vi.index]
            if (!row) return null
            return (
              <div
                role="row"
                key={row.id}
                aria-rowindex={vi.index + 2}
                tabIndex={onRowClick ? 0 : undefined}
                onClick={onRowClick ? () => onRowClick(row.original) : undefined}
                onKeyDown={(e) => onKey(e, row.original)}
                className={cn(
                  'grid items-center border-b border-border/60',
                  onRowClick && 'cursor-pointer hover:bg-elevated/60 focus-visible:bg-elevated',
                )}
                style={{ gridTemplateColumns: template, height: rowHeight }}
              >
                {row.getVisibleCells().map((cell) => (
                  <div
                    role="cell"
                    key={cell.id}
                    // Full value on hover for truncated text cells.
                    title={(() => {
                      const v = cell.getValue()
                      return typeof v === 'string' ? v : undefined
                    })()}
                    className={cn(
                      'truncate px-2',
                      cell.column.columnDef.meta?.align === 'right' && 'text-right',
                    )}
                  >
                    {flexRender(cell.column.columnDef.cell, cell.getContext())}
                  </div>
                ))}
              </div>
            )
          })}
        </div>
      </div>
      {footer && <div className="pt-3">{footer}</div>}
    </div>
  )
}
