import { useQuery } from '@tanstack/react-query'
import { AppWindow, Globe, Hash, Network, Search } from 'lucide-react'
import { Dialog as D } from 'radix-ui'
import { useEffect, useMemo, useState } from 'react'
import { useNavigate } from 'react-router'
import { search } from '../lib/ipc'
import { cn } from '../lib/cn'
import { t } from '../lib/i18n'

interface Item {
  key: string
  icon: typeof Search
  label: string
  hint: string
  to: string
}

function useDebounced<T>(v: T, ms: number) {
  const [d, setD] = useState(v)
  useEffect(() => {
    const t = setTimeout(() => setD(v), ms)
    return () => clearTimeout(t)
  }, [v, ms])
  return d
}

/** Ctrl+K global search over apps, host names, IP prefixes and ports (DB-side). */
export function CommandPalette() {
  const [open, setOpen] = useState(false)
  const [text, setText] = useState('')
  const [active, setActive] = useState(0)
  const nav = useNavigate()
  const q = useDebounced(text.trim(), 150)

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setOpen((o) => !o)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const res = useQuery({ queryKey: ['search', q], queryFn: () => search(q), enabled: open && q.length > 0 })
  const items = useMemo<Item[]>(() => {
    const r = res.data
    if (!r) return []
    const enc = encodeURIComponent
    return [
      ...r.apps.map((a) => ({
        key: `a${a.application_id}`,
        icon: AppWindow,
        label: a.display_name,
        hint: a.exe_name,
        to: `/applications/${a.application_id}`,
      })),
      ...r.hosts.map((h) => ({
        key: `h${h.hostname}`,
        icon: Globe,
        label: h.hostname,
        hint: `Observed DNS · ${h.addresses} address${h.addresses === 1 ? '' : 'es'}`,
        to: `/connections?q=${enc(h.hostname)}`,
      })),
      ...r.addresses.map((a) => ({
        key: `i${a.address}`,
        icon: Network,
        label: a.address,
        hint: `${a.connections} connections`,
        to: `/connections?q=${enc(a.address)}`,
      })),
      ...r.ports.map((p) => ({
        key: `p${p.port}`,
        icon: Hash,
        label: t('Port {port}', { port: p.port }),
        hint: `${p.connections} connections`,
        to: `/connections?q=${p.port}`,
      })),
    ]
  }, [res.data])

  const go = (i: Item | undefined) => {
    if (!i) return
    setOpen(false)
    setText('')
    void nav(i.to)
  }

  return (
    <D.Root open={open} onOpenChange={setOpen}>
      <D.Trigger asChild>
        <button
          type="button"
          className="flex h-8 w-full items-center gap-2 rounded-md border border-border bg-bg/40 px-2.5 text-[13px] text-fg-3 hover:text-fg-2"
        >
          <Search size={14} aria-hidden />
          <span className="flex-1 text-left">{t('Search')}</span>
          <kbd className="rounded border border-border px-1 text-[10px]">{t('Ctrl K')}</kbd>
        </button>
      </D.Trigger>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 bg-black/50" />
        <D.Content
          aria-describedby={undefined}
          className="fixed top-[15%] left-1/2 z-50 w-[min(92vw,560px)] -translate-x-1/2 glass-strong animate-enter overflow-hidden rounded-(--radius-panel)"
        >
          <D.Title className="sr-only">{t('Search Netra')}</D.Title>
          <div className="flex items-center gap-2 border-b border-border px-3">
            <Search size={16} className="text-fg-3" aria-hidden />
            <input
              autoFocus
              value={text}
              onChange={(e) => {
                setText(e.target.value)
                setActive(0)
              }}
              onKeyDown={(e) => {
                if (e.key === 'ArrowDown') {
                  e.preventDefault()
                  setActive((a) => Math.min(a + 1, items.length - 1))
                } else if (e.key === 'ArrowUp') {
                  e.preventDefault()
                  setActive((a) => Math.max(a - 1, 0))
                } else if (e.key === 'Enter') go(items[active])
              }}
              role="combobox"
              aria-expanded={items.length > 0}
              aria-controls="netra-search-results"
              aria-activedescendant={items[active] ? `sr-${items[active].key}` : undefined}
              placeholder={t('Application, host name, IP address or port')}
              className="h-12 flex-1 bg-transparent text-[14px] outline-none placeholder:text-fg-3"
            />
          </div>
          <ul id="netra-search-results" role="listbox" className="max-h-80 overflow-y-auto p-1">
            {q && res.isFetched && items.length === 0 && (
              <li className="px-3 py-6 text-center text-[14px] text-fg-3">{t('No matches.')}</li>
            )}
            {items.map((i, idx) => {
              const Icon = i.icon
              return (
                <li
                  key={i.key}
                  id={`sr-${i.key}`}
                  role="option"
                  aria-selected={idx === active}
                  onMouseEnter={() => setActive(idx)}
                  onClick={() => go(i)}
                  className={cn(
                    'flex cursor-pointer items-center gap-3 rounded-md px-3 py-2 text-[14px]',
                    idx === active && 'bg-elevated',
                  )}
                >
                  <Icon size={15} className="text-fg-3" aria-hidden />
                  <span className="truncate">{i.label}</span>
                  <span className="ml-auto shrink-0 text-[13px] text-fg-3">{i.hint}</span>
                </li>
              )
            })}
          </ul>
          <p className="border-t border-border px-3 py-1.5 text-[12px] text-fg-3">
            {t('Host names and IPs match by prefix · ↑↓ to move · Enter to open')}
          </p>
        </D.Content>
      </D.Portal>
    </D.Root>
  )
}
