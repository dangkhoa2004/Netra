// Ported from Nexdo (src/components/layout/Snowfall.tsx): canvas snow that pauses when the
// window is hidden/unfocused, after 60 s without input, on reduced motion, and slows on battery.
import { memo, useEffect, useRef } from 'react'

interface BatteryStatus extends EventTarget {
  readonly charging: boolean
}

// Cache the glow in a small transparent bitmap instead of blurring every flake per frame.
function makeSprite(radius: number) {
  const image = document.createElement('canvas')
  image.width = image.height = 32
  const ctx = image.getContext('2d')
  if (!ctx) return null
  ctx.fillStyle = 'white'
  ctx.shadowColor = 'rgba(255,255,255,0.9)'
  ctx.shadowBlur = radius * 2
  ctx.beginPath()
  ctx.arc(16, 16, radius, 0, Math.PI * 2)
  ctx.fill()
  return image
}

function createFlake(width: number, height: number, sprites: HTMLCanvasElement[]) {
  return {
    x: Math.random() * width,
    y: Math.random() * height,
    vy: 24 + Math.random() * 40,
    drift: 6 + Math.random() * 14,
    phase: Math.random() * Math.PI * 2,
    alpha: 0.75 + Math.random() * 0.25,
    sprite: sprites[Math.floor(Math.random() * sprites.length)] as HTMLCanvasElement,
  }
}

export const Snowfall = memo(function Snowfall({ enabled }: { enabled: boolean }) {
  const ref = useRef<HTMLCanvasElement>(null)

  useEffect(() => {
    const canvas = ref.current
    if (!enabled || !canvas) return
    const ctx = canvas.getContext('2d')
    if (!ctx) return
    const motion = window.matchMedia('(prefers-reduced-motion: reduce)')
    const sprites = [2, 3, 4].map(makeSprite).filter((s): s is HTMLCanvasElement => s !== null)
    if (!sprites.length) return

    let battery: BatteryStatus | undefined
    let disposed = false
    let frame: number | null = null
    let wake: number | undefined
    let lastInput = performance.now()
    let last = 0
    let next = 0
    let width = 0
    let height = 0
    let interval = 1000 / 30
    const flakes: ReturnType<typeof createFlake>[] = []

    const stop = () => {
      window.clearTimeout(wake)
      if (frame !== null) cancelAnimationFrame(frame)
      frame = null
      wake = undefined
    }

    const draw = (now: number) => {
      frame = null
      if (now - lastInput >= 60_000) return
      // Sleep between paints, including on high-refresh displays. Keep the
      // target clock independent of the actual refresh rate to avoid drift.
      if (now < next - 0.5) {
        frame = requestAnimationFrame(draw)
        return
      }
      const dt = Math.min(Math.max(now - last, 0) / 1000, 0.1)
      last = now
      next = Math.max(next + interval, now + interval / 2)
      ctx.clearRect(0, 0, width, height)
      for (const flake of flakes) {
        flake.y += flake.vy * dt
        flake.phase += dt * 0.9
        if (flake.y > height + 12) {
          flake.y = -12
          flake.x = Math.random() * width
        }
        ctx.globalAlpha = flake.alpha
        const x = flake.x + Math.sin(flake.phase) * flake.drift
        ctx.drawImage(flake.sprite, x - 16, flake.y - 16)
      }
      wake = window.setTimeout(
        () => {
          wake = undefined
          frame = requestAnimationFrame(draw)
        },
        Math.max(0, next - performance.now() - 5),
      )
    }

    const sync = () => {
      if (document.hidden || !document.hasFocus() || motion.matches) {
        stop()
        // Release the full backing store while the window is inactive.
        if (canvas.width !== 1) canvas.width = canvas.height = 1
        return
      }
      const saving = battery?.charging === false
      interval = 1000 / (saving ? 24 : 30)
      const w = Math.max(1, window.innerWidth)
      const h = Math.max(1, window.innerHeight)
      const area = w * h
      const scale = Math.min(saving ? 0.75 : 1, Math.sqrt((saving ? 800000 : 1600000) / area))
      const pixelsX = Math.max(1, Math.round(w * scale))
      const pixelsY = Math.max(1, Math.round(h * scale))
      if (canvas.width !== pixelsX || canvas.height !== pixelsY) {
        canvas.width = pixelsX
        canvas.height = pixelsY
      }
      ctx.setTransform(pixelsX / w, 0, 0, pixelsY / h, 0, 0)
      for (const flake of flakes) {
        flake.x *= w / width
        flake.y *= h / height
      }
      width = w
      height = h
      const density = saving ? 44000 : 24000
      const count = Math.min(saving ? 28 : 60, Math.max(8, Math.round(area / density)))
      if (flakes.length > count) flakes.length = count
      while (flakes.length < count) flakes.push(createFlake(w, h, sprites))
      if (frame === null && wake === undefined) {
        lastInput = last = next = performance.now()
        frame = requestAnimationFrame(draw)
      }
    }

    const device = navigator as Navigator & { getBattery?: () => Promise<BatteryStatus> }
    device
      .getBattery?.()
      .then((status) => {
        if (disposed) return
        battery = status
        battery.addEventListener('chargingchange', sync)
        sync()
      })
      .catch(() => {
        // Keep the standard limits when battery information is unavailable.
      })

    const onInput = () => {
      if (motion.matches || document.hidden || !document.hasFocus()) return
      lastInput = performance.now()
      if (frame === null && wake === undefined) sync()
    }
    const inputs = ['pointermove', 'pointerdown', 'keydown', 'wheel'] as const
    for (const event of inputs) window.addEventListener(event, onInput, { passive: true })
    const events = ['resize', 'focus', 'blur'] as const
    for (const event of events) window.addEventListener(event, sync)
    document.addEventListener('visibilitychange', sync)
    motion.addEventListener('change', sync)
    sync()
    return () => {
      disposed = true
      stop()
      for (const event of inputs) window.removeEventListener(event, onInput)
      for (const event of events) window.removeEventListener(event, sync)
      document.removeEventListener('visibilitychange', sync)
      motion.removeEventListener('change', sync)
      battery?.removeEventListener('chargingchange', sync)
    }
  }, [enabled])

  if (!enabled) return null
  return <canvas ref={ref} aria-hidden className="pointer-events-none fixed inset-0 z-40 h-full w-full" />
})
