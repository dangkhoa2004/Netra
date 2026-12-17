import { useEffect, useState } from 'react'
import { isTauri } from '../lib/ipc'
import icon from '../assets/brand/netra-icon-32.png'
import { t } from '../lib/i18n'

/* Custom title bar (decorations are off): centred title, window lights on the
   right. The bar is a Tauri drag region; double-click maximizes, as on
   Windows. Close follows Netra's close-to-tray preference (handled in Rust). */

const LIGHTS = {
  minimize: { color: '#febc2e', ring: '#dea123', label: t('Minimize') },
  zoom: { color: '#28c840', ring: '#1aab29', label: t('Maximize') },
  close: { color: '#ff5f57', ring: '#e0443e', label: t('Close') },
} as const

async function currentWindow() {
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  return getCurrentWindow()
}

export function TitleBar({ title = t('Netra') }: { title?: string }) {
  const host = isTauri()
  const [maximized, setMaximized] = useState(false)
  const [focused, setFocused] = useState(true)
  const [hover, setHover] = useState(false)

  useEffect(() => {
    if (!host) return
    let disposed = false
    const stops: (() => void)[] = []
    void (async () => {
      const win = await currentWindow()
      stops.push(await win.onResized(() => void win.isMaximized().then(setMaximized)))
      stops.push(await win.onFocusChanged(({ payload }) => setFocused(payload)))
      setMaximized(await win.isMaximized())
      if (disposed) stops.forEach((s) => s())
    })()
    const onFocus = () => setFocused(true)
    window.addEventListener('focus', onFocus)
    return () => {
      disposed = true
      stops.forEach((s) => s())
      window.removeEventListener('focus', onFocus)
    }
  }, [host])

  const act = (kind: keyof typeof LIGHTS) => async () => {
    const win = await currentWindow()
    if (kind === 'minimize') await win.minimize()
    else if (kind === 'zoom') await win.toggleMaximize()
    else await win.close()
  }

  return (
    <header
      data-tauri-drag-region
      className="relative z-30 flex h-10 shrink-0 items-center px-3.5"
      style={{
        background:
          'linear-gradient(90deg, color-mix(in srgb, var(--color-primary) 30%, transparent), color-mix(in srgb, var(--color-primary) 10%, transparent) 45%, transparent 75%)',
      }}
    >
      <div
        data-tauri-drag-region
        className="pointer-events-none absolute inset-0 flex items-center justify-center gap-2 select-none"
      >
        <img src={icon} alt="" className="size-4 rounded-[4px]" draggable={false} />
        <span className="text-[13px] font-semibold tracking-wide text-fg-2">{title}</span>
      </div>
      {host && (
        <div
          className="relative ml-auto flex items-center gap-2"
          onPointerEnter={() => setHover(true)}
          onPointerLeave={() => setHover(false)}
        >
          {(Object.keys(LIGHTS) as (keyof typeof LIGHTS)[]).map((kind) => {
            const l = LIGHTS[kind]
            const label = kind === 'zoom' && maximized ? t('Restore') : l.label
            return (
              <button
                key={kind}
                type="button"
                aria-label={label}
                title={label}
                onClick={() => void act(kind)()}
                className="flex size-3 items-center justify-center rounded-full"
                style={{
                  background: focused ? l.color : 'var(--color-fg-3)',
                  boxShadow: `inset 0 0 0 0.5px ${focused ? l.ring : 'rgba(0,0,0,0.12)'}`,
                  opacity: focused ? 1 : 0.45,
                }}
              >
                <svg
                  viewBox="0 0 12 12"
                  className={`size-2.5 transition-opacity ${hover ? 'opacity-100' : 'opacity-0'}`}
                  aria-hidden
                >
                  {kind === 'close' && (
                    <path
                      d="M3.5 3.5l5 5M8.5 3.5l-5 5"
                      stroke="rgba(0,0,0,0.55)"
                      strokeWidth="1.3"
                      strokeLinecap="round"
                    />
                  )}
                  {kind === 'minimize' && (
                    <path d="M3 6h6" stroke="rgba(0,0,0,0.55)" strokeWidth="1.3" strokeLinecap="round" />
                  )}
                  {kind === 'zoom' && <path d="M3.4 8.6V4.6l4 4zM8.6 3.4v4l-4-4z" fill="rgba(0,0,0,0.55)" />}
                </svg>
              </button>
            )
          })}
        </div>
      )}
    </header>
  )
}
