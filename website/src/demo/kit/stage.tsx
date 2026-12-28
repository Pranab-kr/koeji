/* Stageshow's Stage and Act, narrowed to the visible, once-only, cursorless
   scene used here. The layout switches in CSS at the compact width. */
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useReducedMotion } from './reduced-motion'
import './stage.css'

export type Act<S> = {
  wait(ms: number): Promise<void>
  put(patch: Partial<S>): void
  mark(name: string): void
}

type StageProps<S> = {
  initial: S
  poster: S
  script: (a: Act<S>) => Promise<void>
  children: (state: S) => ReactNode
}

export function Stage<S>({ initial, poster, script, children }: StageProps<S>) {
  const root = useRef<HTMLDivElement>(null)
  const reduced = useReducedMotion()
  const [state, setState] = useState(initial)

  useEffect(() => {
    const stage = root.current!
    if (reduced) {
      setState(initial)
      return
    }
    let onScreen = false
    let playing = false
    let timer = 0
    let finished = false

    function update() {
      if (finished) return
      if (!onScreen || document.hidden) {
        window.clearTimeout(timer)
        playing = false
        stage.setAttribute('data-offscreen', '')
        stage.removeAttribute('data-mark')
        setState(initial)
      } else if (!playing) {
        playing = true
        stage.removeAttribute('data-offscreen')
        void script({
          mark(name) { stage.dataset.mark = name },
          put(patch) { setState(previous => ({ ...previous, ...patch })) },
          wait(ms) { return new Promise(resolve => { timer = window.setTimeout(resolve, ms) }) },
        }).then(() => { finished = true })
      }
    }

    const observer = new IntersectionObserver(([entry]) => {
      onScreen = entry.intersectionRatio >= 0.5
      update()
    }, { threshold: [0, 0.5] })
    observer.observe(stage)
    document.addEventListener('visibilitychange', update)
    return () => {
      observer.disconnect()
      document.removeEventListener('visibilitychange', update)
      window.clearTimeout(timer)
    }
  }, [initial, script, reduced])

  return (
    <div className="ss-fit">
      <div ref={root} className="ss-stage" data-theme="light" data-fidelity="realistic"
        data-still={reduced || undefined}>
        {children(reduced ? poster : state)}
      </div>
    </div>
  )
}
