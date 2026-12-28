import { StrictMode, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { ArrowUpRight, Menu, X } from 'lucide-react'
import { FaGithub } from 'react-icons/fa6'
import icon from '../../crates/ui/icon.svg'
import { downloads, version } from './platform'
import { VoiceSample } from './VoiceSample'
import { Meadow } from './Meadow'
import { Guide } from './Guide'
import '@fontsource-variable/dm-sans/wght.css'
import '@fontsource/instrument-serif/latin-400.css'
import '@fontsource/instrument-serif/latin-400-italic.css'
import './style.css'

const repo = 'https://github.com/Pranab-kr/koeji'
const navigation = [
  ['how', 'How it works'],
  ['features', 'Features'],
  ['setup', 'Setup guide'],
  ['faq', 'FAQ'],
]

function Brand() {
  return (
    <a href="#home" className="brand">
      <img src={icon} alt="" width="38" height="38" />
      Koeji
    </a>
  )
}

function Header() {
  const [open, setOpen] = useState(false)
  return (
    <header
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false)
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') setOpen(false)
      }}
    >
      <Brand />
      <a className="github" href={repo}>
        <FaGithub size={19} />
        GitHub
        <ArrowUpRight size={15} />
      </a>
      <button
        className="hamburger"
        aria-label={open ? 'Close menu' : 'Open menu'}
        aria-expanded={open}
        aria-controls="sections"
        onClick={() => setOpen(!open)}
      >
        {open ? <X /> : <Menu />}
      </button>
      <nav id="sections" className={open ? 'open' : ''} aria-label="Main">
        {navigation.map(([id, label]) => (
          <a key={id} href={'#' + id} onClick={() => setOpen(false)}>
            {label}
          </a>
        ))}
      </nav>
    </header>
  )
}

function App() {
  return (
    <>
      <main>
        <section className="hero" id="home">
          <Meadow />
          <Header />
          <div className="intro">
            <a className="version" href={downloads.release}>
              <span>{version}</span>
              Release notes
              <ArrowUpRight size={14} />
            </a>
            <h1>
              <span>
                <span>Speak</span> <span>naturally.</span>
              </span>{' '}
              <span>
                <span>Write</span> <em>effortlessly.</em>
              </span>
            </h1>
            <p>
              Koeji turns speech into clean text in any app. <br />
              Dictate on your device or in the cloud.
            </p>
            <VoiceSample />
          </div>
        </section>
        <Guide />
      </main>
      <footer className="wrap">
        <Brand />
        <a href={downloads.release}>Releases</a>
        <a href={repo + '/issues'}>Report an issue</a>
        <a href={repo}>
          <FaGithub size={17} /> GitHub
        </a>
      </footer>
    </>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
