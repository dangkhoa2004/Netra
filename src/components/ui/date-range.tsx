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
import { dateLocale, t } from '../../lib/i18n'

const PRESETS = Object.keys(RANGE_LABELS) as RangePreset[]

/** Preset buttons plus a "Custom" popover with native date inputs. */
export function DateRangeControl({
  value,
  onChange,
}: {
  value: RangeSelection
  onChange: (v: RangeSelection) => void
}) {
  const [today] = useState(() => format(new Date(), 'yyyy-MM-dd', { locale: dateLocale }))
  const [open, setOpen] = useState(false)
  const [from, setFrom] = useState(value.kind === 'custom' ? value.from : today)
  const [to, setTo] = useState(value.kind === 'custom' ? value.to : today)
  const error = validateCustom(from, to)

  const item = (active: boolean) =>
    cn(
      'rounded-full px-3.5 py-1 text-[14px]',
      active ? 'glass-pill font-semibold text-fg' : 'text-fg-2 hover:text-fg',
    )

  return (
    <div
      role="group"
      aria-label={t('Time range')}
      className="inline-flex rounded-full border border-border bg-surface p-0.5"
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
            {value.kind === 'custom' ? describeSelection(value) : t('Custom')}
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            align="end"
            sideOffset={6}
            className="glass-strong animate-enter z-50 w-72 rounded-card p-4"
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
              <label className="flex flex-col gap-1 text-[13px] text-fg-2">
                {t('From')}
                <input
                  type="date"
                  value={from}
                  max={today}
                  onChange={(e) => setFrom(e.target.value)}
                  className="h-8 rounded-md border border-border bg-surface px-2 text-[14px] text-fg [color-scheme:dark] [:root[data-theme=light]_&]:[color-scheme:light]"
                />
              </label>
              <label className="flex flex-col gap-1 text-[13px] text-fg-2">
                {t('To (inclusive)')}
                <input
                  type="date"
                  value={to}
                  max={today}
                  onChange={(e) => setTo(e.target.value)}
                  className="h-8 rounded-md border border-border bg-surface px-2 text-[14px] text-fg [color-scheme:dark] [:root[data-theme=light]_&]:[color-scheme:light]"
                />
              </label>
              {error && (
                <p role="alert" className="text-[13px] text-warning">
                  {error}
                </p>
              )}
              <div className="flex justify-end gap-2">
                <Popover.Close asChild>
                  <Button size="sm">{t('Cancel')}</Button>
                </Popover.Close>
                <Button size="sm" variant="primary" type="submit" disabled={!!error}>
                  {t('Apply')}
                </Button>
              </div>
            </form>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  )
}
