import type { CSSProperties } from 'react'
import gift from '../assets/christmas/gift.webp'
import santa from '../assets/christmas/santa.webp'
import snowman from '../assets/christmas/snowman.webp'
import tree from '../assets/christmas/tree.webp'
import { useUi } from '../stores/ui'
import { Snowfall } from './Snowfall'

interface Piece {
  src: string
  height: string
  place: CSSProperties
}

/* Layout after Nexdo's ChristmasDecor: edges first so page content stays readable. */
const PIECES: Piece[] = [
  { src: tree, height: 'min(20vh,190px)', place: { left: '15rem', bottom: 0 } },
  { src: santa, height: 'min(25vh,230px)', place: { right: 0, bottom: 0 } },
  { src: snowman, height: 'min(13vh,120px)', place: { right: '1%', top: '11vh' } },
  { src: gift, height: 'min(9vh,80px)', place: { left: '58%', bottom: '1%' } },
  { src: gift, height: 'min(7vh,64px)', place: { left: '36%', bottom: '2%' } },
  { src: tree, height: 'min(12vh,118px)', place: { right: '23%', bottom: 0 } },
  { src: snowman, height: 'min(8vh,74px)', place: { left: '78%', top: '7vh' } },
  { src: gift, height: 'min(6vh,56px)', place: { right: '9%', bottom: '2%' } },
]

/** Seasonal layer behind the content; decorative only (hidden from AT, no pointer input). */
export function SeasonArt() {
  const season = useUi((s) => s.season)
  const snow = useUi((s) => s.snowfall)
  if (season !== 'christmas') return null
  return (
    <>
      <div aria-hidden className="pointer-events-none fixed inset-0 z-0 overflow-hidden">
        {PIECES.map((p, i) => (
          <img
            key={i}
            src={p.src}
            alt=""
            draggable={false}
            className="season-art absolute w-auto select-none"
            style={{ height: p.height, ...p.place }}
          />
        ))}
      </div>
      <Snowfall enabled={snow} />
    </>
  )
}
