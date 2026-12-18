import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef } from 'react'
import { useLocation, useNavigate } from 'react-router'
import { getUiPrefs, isTauri } from '../lib/ipc'

/** Tray → page navigation, and the configured start page on first load. */
export function ShellEvents() {
  const nav = useNavigate()
  const location = useLocation()
  const startHandled = useRef(false)

  useEffect(() => {
    if (!isTauri()) return
    const un = listen<string>('netra://navigate', (e) => void nav(`/${e.payload}`))
    return () => void un.then((f) => f())
  }, [nav])

  useEffect(() => {
    if (!isTauri() || startHandled.current) return
    startHandled.current = true
    if (location.pathname !== '/overview') return
    void getUiPrefs()
      .then((p) => p.startup_page !== 'overview' && nav(`/${p.startup_page}`, { replace: true }))
      .catch(() => undefined)
  }, [location.pathname, nav])

  return null
}
