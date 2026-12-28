import { useEffect, useId, useRef, useState } from 'react'
import { ArrowUpRight, ChevronDown, Download } from 'lucide-react'
import { FaLinux, FaWindows } from 'react-icons/fa6'
import { detectPlatform, downloads } from './platform'

const platform = detectPlatform()
const packages = [
  ['windows', 'Windows installer', '.exe'],
  ['portable', 'Windows portable', '.zip'],
  ['linux', 'Linux portable', '.tar.zst'],
  ['arch', 'Arch Linux', '.pkg.tar.zst'],
] as const

export function DownloadButton() {
  const [expanded, setExpanded] = useState(false)
  const container = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const id = useId()

  useEffect(() => {
    if (!expanded) return
    function outside(event: Event) {
      if (!container.current?.contains(event.target as Node)) setExpanded(false)
    }
    function handleKey(event: KeyboardEvent) {
      if (event.key !== 'Escape') return
      setExpanded(false)
      trigger.current?.focus()
    }
    document.addEventListener('pointerdown', outside)
    document.addEventListener('focusin', outside)
    document.addEventListener('keydown', handleKey)
    return () => {
      document.removeEventListener('pointerdown', outside)
      document.removeEventListener('focusin', outside)
      document.removeEventListener('keydown', handleKey)
    }
  }, [expanded])

  return (
    <div className="download" ref={container}>
      <div className="primary">
        {platform && (
          <a href={downloads[platform]}>
            {platform === 'windows' ? (
              <>
                <FaWindows />
                Download for Windows
              </>
            ) : (
              <>
                <FaLinux />
                Download for Linux
              </>
            )}
          </a>
        )}
        <button
          ref={trigger}
          aria-expanded={expanded}
          aria-controls={id}
          aria-label={platform ? 'Other downloads' : undefined}
          onClick={() => setExpanded(!expanded)}
        >
          {!platform && (
            <>
              <Download size={18} />
              Download Koeji
            </>
          )}
          <ChevronDown size={17} />
        </button>
      </div>
      {expanded && (
        <div id={id} className="download-menu" onClick={() => setExpanded(false)}>
          <small>Desktop downloads · x64</small>
          {packages.map(([key, name, ext]) => (
            <a href={downloads[key]} key={key}>
              {key === 'windows' || key === 'portable' ? <FaWindows /> : <FaLinux />}
              {name}
              <span>{ext}</span>
            </a>
          ))}
          <a href={downloads.release}>
            Release notes &amp; checksums <ArrowUpRight size={15} />
          </a>
        </div>
      )}
    </div>
  )
}
