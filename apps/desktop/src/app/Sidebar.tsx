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
import { NavLink } from 'react-router'
import { CollectorBadge } from '../components/CollectorBadge'
import { CommandPalette } from '../components/CommandPalette'
import { useAlerts } from '../hooks/useAlerts'
import { Tooltip } from '../components/ui/tooltip'
import { useUi, type ThemePref } from '../stores/ui'

const NEXT_THEME: Record<ThemePref, ThemePref> = { dark: 'light', light: 'system', system: 'dark' }
const THEME_ICON = { dark: Moon, light: Sun, system: Monitor }
const THEME_LABEL = { dark: 'Dark', light: 'Light', system: 'System' }

interface NavItem {
  to: string
  label: string
  icon: LucideIcon
}

const GROUPS: NavItem[][] = [
  [{ to: '/overview', label: 'Overview', icon: Gauge }],
  [
    { to: '/activity', label: 'Activity', icon: Activity },
    { to: '/applications', label: 'Applications', icon: AppWindow },
  ],
  [
    { to: '/network', label: 'Network', icon: Network },
    { to: '/connections', label: 'Connections', icon: Cable },
    { to: '/map', label: 'Network Map', icon: Share2 },
  ],
  [{ to: '/analytics', label: 'Analytics', icon: BarChart3 }],
  [{ to: '/alerts', label: 'Alerts', icon: Bell }],
]

function Item({ item, collapsed, badge }: { item: NavItem; collapsed: boolean; badge?: number }) {
  const Icon = item.icon
  return (
    <NavLink
      to={item.to}
      title={collapsed ? item.label : undefined}
      className={({ isActive }) =>
        `relative flex h-9 items-center gap-3 rounded-lg px-3 text-[13px] transition-colors ${
          isActive ? 'bg-elevated text-fg' : 'text-fg-2 hover:bg-elevated/60 hover:text-fg'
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
              : 'rounded-full bg-primary/20 px-1.5 text-[11px] text-primary'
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
  const unread = useAlerts().data?.unread ?? 0
  return (
    <nav
      aria-label="Primary"
      className={`flex shrink-0 flex-col border-r border-border bg-surface transition-[width] duration-200 ${
        collapsed ? 'w-[60px]' : 'w-[220px]'
      }`}
    >
      <div className="flex h-14 items-center gap-2.5 px-4">
        <img src="/favicon.svg" alt="" className="size-6" />
        {!collapsed && (
          <div className="leading-tight">
            <div className="text-[15px] font-semibold tracking-tight">Netra</div>
            <div className="text-[11px] text-fg-3">See what your apps are doing.</div>
          </div>
        )}
      </div>
      <div className="flex flex-1 flex-col gap-3 px-2 py-2">
        {!collapsed && <CommandPalette />}
        {GROUPS.map((g, i) => (
          <div key={i} className="flex flex-col gap-0.5">
            {g.map((item) => (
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
        <CollectorBadge compact={collapsed} />
        <Item item={{ to: '/settings', label: 'Settings', icon: Settings }} collapsed={collapsed} />
        <Tooltip
          content={`Theme: ${THEME_LABEL[theme]} (click for ${THEME_LABEL[NEXT_THEME[theme]]})`}
          side="right"
        >
          <button
            type="button"
            onClick={() => setTheme(NEXT_THEME[theme])}
            aria-label={`Theme: ${THEME_LABEL[theme]}. Switch to ${THEME_LABEL[NEXT_THEME[theme]]}`}
            className="flex h-9 items-center gap-3 rounded-lg px-3 text-[13px] text-fg-3 hover:bg-elevated/60 hover:text-fg"
          >
            <ThemeIcon size={17} aria-hidden />
            {!collapsed && <span>Theme: {THEME_LABEL[theme]}</span>}
          </button>
        </Tooltip>
        <button
          type="button"
          onClick={toggle}
          aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          className="flex h-9 items-center gap-3 rounded-lg px-3 text-[13px] text-fg-3 hover:bg-elevated/60 hover:text-fg"
        >
          {collapsed ? <PanelLeftOpen size={17} aria-hidden /> : <PanelLeftClose size={17} aria-hidden />}
          {!collapsed && <span>Collapse</span>}
        </button>
      </div>
    </nav>
  )
}
