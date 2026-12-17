import { format } from 'date-fns'
import { CalendarRange } from 'lucide-react'
import { Popover } from 'radix-ui'
import { useState } from 'react'
import {
  describeSelection,
  RANGE_LABELS,
  validateCustom,
  type RangePreset,
  type RangeSelection,
} from '../../lib/range'
import { cn } from '../../lib/cn'
import { Button } from './button'

const PRESETS = Object.keys(RANGE_LABELS) as RangePreset[]

/** Preset buttons plus a "Custom" popover with native date inputs. */
export function DateRangeControl({
  value,
  onChange,
}: {
  value: RangeSelection
  onChange: (v: RangeSelection) => void
}) {
  const [today] = useState(() => format(new Date(), 'yyyy-MM-dd'))
  const [open, setOpen] = useState(false)
  const [from, setFrom] = useState(value.kind === 'custom' ? value.from : today)
  const [to, setTo] = useState(value.kind === 'custom' ? value.to : today)
  const error = validateCustom(from, to)

  const item = (active: boolean) =>
    cn('rounded-md px-3 py-1 text-[13px]', active ? 'bg-elevated text-fg' : 'text-fg-2 hover:text-fg')

  return (
    <div
      role="group"
      aria-label="Time range"
      className="inline-flex rounded-lg border border-border bg-surface p-0.5"
    >
      {PRESETS.map((p) => (
        <button
          key={p}
          type="button"
          aria-pressed={value.kind === 'preset' && value.preset === p}
          className={item(value.kind === 'preset' && value.preset === p)}
          onClick={() => onChange({ kind: 'preset', preset: p })}
        >
          {RANGE_LABELS[p]}
        </button>
      ))}
      <Popover.Root open={open} onOpenChange={setOpen}>
        <Popover.Trigger asChild>
          <button
            type="button"
            aria-pressed={value.kind === 'custom'}
            className={cn(item(value.kind === 'custom'), 'inline-flex items-center gap-1.5')}
          >
            <CalendarRange size={14} aria-hidden />
            {value.kind === 'custom' ? describeSelection(value) : 'Custom'}
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            align="end"
            sideOffset={6}
            className="z-50 w-72 rounded-card border border-border bg-elevated p-4 shadow-xl shadow-black/30"
          >
            <form
              className="flex flex-col gap-3"
              onSubmit={(e) => {
                e.preventDefault()
                if (!error) {
                  onChange({ kind: 'custom', from, to })
                  setOpen(false)
                }
              }}
            >
              <label className="flex flex-col gap-1 text-[12px] text-fg-2">
                From
                <input
                  type="date"
                  value={from}
                  max={today}
                  onChange={(e) => setFrom(e.target.value)}
                  className="h-8 rounded-md border border-border bg-surface px-2 text-[13px] text-fg [color-scheme:dark] [:root[data-theme=light]_&]:[color-scheme:light]"
                />
              </label>
              <label className="flex flex-col gap-1 text-[12px] text-fg-2">
                To (inclusive)
                <input
                  type="date"
                  value={to}
                  max={today}
                  onChange={(e) => setTo(e.target.value)}
                  className="h-8 rounded-md border border-border bg-surface px-2 text-[13px] text-fg [color-scheme:dark] [:root[data-theme=light]_&]:[color-scheme:light]"
                />
              </label>
              {error && (
                <p role="alert" className="text-[12px] text-warning">
                  {error}
                </p>
              )}
              <div className="flex justify-end gap-2">
                <Popover.Close asChild>
                  <Button size="sm">Cancel</Button>
                </Popover.Close>
                <Button size="sm" variant="primary" type="submit" disabled={!!error}>
                  Apply
                </Button>
              </div>
            </form>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  )
}
