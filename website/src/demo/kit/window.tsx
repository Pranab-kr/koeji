/* Native app with unified toolbar and realistic text from Stageshow. */
import type { ReactNode } from 'react'
import './window.css'

function Lights() {
  return (
    <span className="ss-window__lights">
      <span className="ss-window__dot" />
      <span className="ss-window__dot" />
      <span className="ss-window__dot" />
    </span>
  )
}

export function Window({ title, toolbar, children }: {
  title: string
  toolbar: ReactNode
  children: ReactNode
}) {
  return (
    <div className="ss-window" data-lights="grey">
      <div className="ss-window__bar">
        <Lights />
        <span className="ss-window__title" data-toolbar>{title}</span>
        {toolbar}
      </div>
      <div className="ss-window__body">{children}</div>
    </div>
  )
}

export function Text({children, wrap = false}: { children: string; wrap?: boolean }) {
  return <span className="ss-text" data-wrap={wrap || undefined}>{children}</span>
}
