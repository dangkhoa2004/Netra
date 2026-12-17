import {
  Activity,
  AppWindow,
  BarChart3,
  Bell,
  Cable,
  Gauge,
  Share2,
  Monitor,
  Moon,
  Sun,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  type LucideIcon,
} from 'lucide-react'
import { useEffect, useState } from 'react'
import { NavLink } from 'react-router'
import netraIcon from '../assets/brand/netra-icon-128.png'
import netraLogo from '../assets/brand/netra-logo.png'
import { CommandPalette } from '../components/CommandPalette'
import { useAlerts } from '../hooks/useAlerts'
import { Tooltip } from '../components/ui/tooltip'
import { useUi, type ThemePref } from '../stores/ui'
import { t } from '../lib/i18n'

/** True when the light theme is in effect (including System → light). */
function useResolvedLight() {
  const theme = useUi((s) => s.theme)
  const [sysLight, setSysLight] = useState(() => window.matchMedia('(prefers-color-scheme: light)').matches)
  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: light)')
    const on = () => setSysLight(mq.matches)
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  }, [])
  return theme === 'light' || (theme === 'system' && sysLight)
}

const NEXT_THEME: Record<ThemePref, ThemePref> = { dark: 'light', light: 'system', system: 'dark' }
const THEME_ICON = { dark: Moon, light: Sun, system: Monitor }
const THEME_LABEL = { dark: t('Dark'), light: t('Light'), system: t('System') }

interface NavItem {
  to: string
  label: string
  icon: LucideIcon
}

const GROUPS: { label?: string; items: NavItem[] }[] = [
  { items: [{ to: '/overview', label: t('Overview'), icon: Gauge }] },
  {
    label: t('Usage'),
    items: [
      { to: '/activity', label: t('Activity'), icon: Activity },
      { to: '/applications', label: t('Applications'), icon: AppWindow },
    ],
  },
  {
    label: t('Network'),
    items: [
      { to: '/network', label: t('Network'), icon: Network },
      { to: '/connections', label: t('Connections'), icon: Cable },
      { to: '/map', label: t('Network Map'), icon: Share2 },
    ],
  },
  {
    label: t('Insights'),
    items: [
      { to: '/analytics', label: t('Analytics'), icon: BarChart3 },
      { to: '/alerts', label: t('Alerts'), icon: Bell },
    ],
  },
]

function Item({ item, collapsed, badge }: { item: NavItem; collapsed: boolean; badge?: number }) {
  const Icon = item.icon
  return (
    <NavLink
      to={item.to}
      title={collapsed ? item.label : undefined}
      className={({ isActive }) =>
        `relative flex h-9 items-center gap-3 rounded-lg px-3 text-[15px] transition-colors ${
          isActive
            ? 'bg-primary/25 font-semibold text-fg shadow-[inset_0_1px_0_var(--edge-top)]'
            : 'text-fg-2 hover:bg-elevated hover:text-fg'
        }`
      }
    >
      <Icon size={17} strokeWidth={1.75} aria-hidden />
      {!collapsed && <span className="flex-1">{item.label}</span>}
      {!!badge && (
        <span
          aria-label={`${badge} unread`}
          className={
            collapsed
              ? 'absolute ml-4 -mt-4 size-2 rounded-full bg-primary'
              : 'rounded-full bg-primary/20 px-1.5 text-[12px] text-primary'
          }
        >
          {!collapsed && badge}
        </span>
      )}
      {collapsed && <span className="sr-only">{item.label}</span>}
    </NavLink>
  )
}

export function Sidebar() {
  const collapsed = useUi((s) => s.sidebarCollapsed)
  const toggle = useUi((s) => s.toggleSidebar)
  const theme = useUi((s) => s.theme)
  const setTheme = useUi((s) => s.setTheme)
  const ThemeIcon = THEME_ICON[theme]
  const resolvedLight = useResolvedLight()
  const unread = useAlerts().data?.unread ?? 0
  return (
    <nav
      aria-label={t('Primary')}
      className={`glass relative z-10 m-3 mr-0 flex shrink-0 flex-col rounded-(--radius-panel) transition-[width] duration-200 ${
        collapsed ? 'w-[64px]' : 'w-[232px]'
      }`}
    >
      <div className="flex h-16 items-center gap-2.5 px-4">
        {/* Light theme: the full wordmark; dark theme: app icon + name
            (the wordmark's navy lettering would not be readable on dark glass). */}
        {!collapsed && resolvedLight ? (
          <img src={netraLogo} alt="Netra" className="h-9 w-auto" />
        ) : (
          <>
            <img src={netraIcon} alt="" className="size-8 rounded-lg" />
            {!collapsed && (
              <div className="leading-tight">
                <div className="text-[17px] font-bold tracking-tight">{t('Netra')}</div>
                <div className="text-[12px] text-fg-3">{t('See what your apps are doing.')}</div>
              </div>
            )}
          </>
        )}
      </div>
      <div className="flex flex-1 flex-col gap-3 px-2 py-2">
        {!collapsed && <CommandPalette />}
        {GROUPS.map((g, i) => (
          <div key={i} className="flex flex-col gap-0.5">
            {g.label && !collapsed && (
              <div className="px-3 pt-2 pb-1 text-[12px] font-semibold tracking-wider text-fg-3 uppercase">
                {g.label}
              </div>
            )}
            {g.items.map((item) => (
              <Item
                key={item.to}
                item={item}
                collapsed={collapsed}
                badge={item.to === '/alerts' ? unread : undefined}
              />
            ))}
          </div>
        ))}
      </div>
      <div className="flex flex-col gap-1 border-t border-border p-2">
        <Item item={{ to: '/settings', label: t('Settings'), icon: Settings }} collapsed={collapsed} />
        <Tooltip
          content={`Theme: ${THEME_LABEL[theme]} (click for ${THEME_LABEL[NEXT_THEME[theme]]})`}
          side="right"
        >
          <button
            type="button"
            onClick={() => setTheme(NEXT_THEME[theme])}
            aria-label={`Theme: ${THEME_LABEL[theme]}. Switch to ${THEME_LABEL[NEXT_THEME[theme]]}`}
            className="flex h-9 items-center gap-3 rounded-lg px-3 text-[14px] text-fg-3 hover:bg-elevated/60 hover:text-fg"
          >
            <ThemeIcon size={17} aria-hidden />
            {!collapsed && <span>Theme: {THEME_LABEL[theme]}</span>}
          </button>
        </Tooltip>
        <button
          type="button"
          onClick={toggle}
          aria-label={collapsed ? t('Expand sidebar') : t('Collapse sidebar')}
          className="flex h-9 items-center gap-3 rounded-lg px-3 text-[14px] text-fg-3 hover:bg-elevated/60 hover:text-fg"
        >
          {collapsed ? <PanelLeftOpen size={17} aria-hidden /> : <PanelLeftClose size={17} aria-hidden />}
          {!collapsed && <span>{t('Collapse')}</span>}
        </button>
      </div>
    </nav>
  )
}
