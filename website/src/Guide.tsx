import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { BookOpen, Check, Cloud, Copy, HardDrive, Plus } from 'lucide-react'
import { FaLinux, FaWindows } from 'react-icons/fa6'
import DictationDemo from './demo/DictationDemo'
import { detectPlatform, downloads, type Platform } from './platform'
import { DownloadButton } from './Download'
import './guide.css'

const linuxGuide = 'https://github.com/Pranab-kr/koeji/blob/main/docs/LINUX.md'
const styles = [
  [
    'Raw',
    'Keep the original transcript.',
    'So um for Friday we need to book the studio, check the mics and uh send the invites.',
  ],
  [
    'Clean',
    'Remove false starts and tidy up punctuation.',
    'For Friday, we need to book the studio, check the mics, and send the invites.',
  ],
  [
    'Structured',
    'Organize spoken notes into a list.',
    'Friday checklist\n• Book the studio\n• Check the mics\n• Send the invites',
  ],
  [
    'Custom',
    'Use your own prompt, like “Write a friendly team message.”',
    'Hey team! Can we get the studio booked, mics checked, and invites sent by Friday?',
  ],
]

function Switch<T extends string | number>({
  label,
  options,
  selected,
  onSelect,
}: {
  label: string
  options: { value: T; label: ReactNode }[]
  selected: T
  onSelect: (value: T) => void
}) {
  const track = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const group = track.current!
    const active = group.querySelector<HTMLButtonElement>('[aria-pressed=true]')!
    function measure() {
      const bounds = active.getBoundingClientRect()
      group.style.setProperty('--left', bounds.left - group.getBoundingClientRect().left + 'px')
      group.style.setProperty('--width', bounds.width + 'px')
    }
    measure()
    // A font or breakpoint change can shift the active button without resizing it.
    const observer = new ResizeObserver(measure)
    group.querySelectorAll('button').forEach((button) => observer.observe(button))
    return () => observer.disconnect()
  }, [selected])

  return (
    <div className="switch" ref={track} role="group" aria-label={label}>
      {options.map((option) => (
        <button
          type="button"
          key={option.value}
          aria-pressed={selected === option.value}
          onClick={() => onSelect(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  )
}

function Command({ children }: { children: string }) {
  const code = useRef<HTMLElement>(null)
  const [feedback, setFeedback] = useState('')
  const timeout = useRef<number>(undefined)
  useEffect(() => () => clearTimeout(timeout.current), [])

  async function copy() {
    try {
      await navigator.clipboard.writeText(children)
      setFeedback('Copied')
    } catch {
      if (!code.current) return
      window.getSelection()?.selectAllChildren(code.current)
      setFeedback('Selected — copy manually')
    }
    clearTimeout(timeout.current)
    timeout.current = window.setTimeout(() => setFeedback(''), 2000)
  }

  return (
    <div className="command">
      <code ref={code}>{children}</code>
      <button
        type="button"
        onClick={copy}
        aria-label={`Copy command ${children}`}
        title="Copy command"
      >
        {feedback === 'Copied' ? <Check size={17} /> : <Copy size={16} />}
      </button>
      <span role="status">{feedback}</span>
    </div>
  )
}

function LinuxInstall({ arch, onToggle }: { arch: boolean; onToggle: () => void }) {
  const archive = downloads.linux.split('/').pop()!
  const pkg = downloads.arch.split('/').pop()!
  const panels = useRef<HTMLDivElement>(null)
  const standardPane = useRef<HTMLDivElement>(null)
  const archPane = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const container = panels.current
    const active = arch ? archPane.current : standardPane.current
    if (!container || !active) return
    const sync = () => {
      container.style.height = active.offsetHeight + 'px'
    }
    sync()
    const observer = new ResizeObserver(sync)
    observer.observe(active)
    return () => observer.disconnect()
  }, [arch])

  return (
    <>
      <div className="step-head">
        <h3>Install Koeji for Linux</h3>
        <button
          type="button"
          role="switch"
          aria-checked={arch}
          className="arch-toggle"
          onClick={onToggle}
        >
          <span>Arch Linux</span>
          <span className="arch-track" aria-hidden="true">
            <span className="arch-thumb" />
          </span>
        </button>
      </div>
      <div className="linux-panels" ref={panels}>
        <div
          ref={standardPane}
          className="linux-pane"
          data-variant="standard"
          data-active={!arch}
          aria-hidden={arch}
          inert={arch}
        >
          <p>
            Download the <a href={downloads.linux}>x86_64 archive</a>. Open a terminal in your
            download folder and extract it with Zstandard.
          </p>
          <Command>{`tar --zstd -xf ${archive}`}</Command>
          <p>Start Koeji from the extracted folder.</p>
          <Command>{`cd ${archive.replace(/\.tar\.zst$/, '')} && ./koeji`}</Command>
        </div>
        <div
          ref={archPane}
          className="linux-pane"
          data-variant="arch"
          data-active={arch}
          aria-hidden={!arch}
          inert={!arch}
        >
          <p>
            Download the <a href={downloads.arch}>Arch package</a> for a native install. Open a
            terminal in your download folder and install it with pacman.
          </p>
          <Command>{`sudo pacman -U ./${pkg}`}</Command>
          <p>Open Koeji from your app menu or start it from a terminal.</p>
          <Command>koeji</Command>
        </div>
      </div>
      <p className="linux-help">
        See the <a href={linuxGuide}>Linux desktop guide</a> for dependencies and shortcuts.
      </p>
    </>
  )
}

function Features() {
  const [style, select] = useState(1)
  return (
    <section id="features" className="wrap features">
      <div className="eyebrow">Features</div>
      <h2>
        One thought, <em>four ways.</em>
      </h2>
      <Switch
        label="Rewrite style"
        selected={style}
        onSelect={select}
        options={styles.map(([label], value) => ({ label, value }))}
      />
      <div className="example" aria-live="polite">
        <div key={style}>{styles[style][2]}</div>
        <p>{styles[style][1]}</p>
      </div>
      <div className="details">
        <article>
          <HardDrive />
          <h3>Work offline</h3>
          <p>
            Download Whisper or Parakeet once. Choose Raw or a local rewriter to keep both audio and
            text on your computer.
          </p>
        </article>
        <article>
          <Cloud />
          <h3>Mix local and cloud</h3>
          <p>
            Transcribe locally and let a cloud model edit the text, or pick different providers for
            each step.
          </p>
        </article>
        <article>
          <BookOpen />
          <h3>Teach Koeji your words</h3>
          <p>
            Add names and technical terms to your dictionary. Turn a spoken phrase like “my
            sign-off” into a full email signature.
          </p>
        </article>
      </div>
    </section>
  )
}

function Setup() {
  const [platform, select] = useState<Platform>(detectPlatform() ?? 'windows')
  const [arch, setArch] = useState(false)
  const windows = platform === 'windows'
  return (
    <section id="setup" className="wrap two">
      <div>
        <div className="eyebrow">Setup guide</div>
        <h2>
          Your first <br />
          <em>dictation.</em>
        </h2>
        <Switch<Platform>
          label="Setup instructions"
          selected={platform}
          onSelect={select}
          options={[
            {
              value: 'windows',
              label: (
                <>
                  <FaWindows /> Windows
                </>
              ),
            },
            {
              value: 'linux',
              label: (
                <>
                  <FaLinux /> Linux
                </>
              ),
            },
          ]}
        />
      </div>
      <ol className="steps" aria-live="polite">
        <li>
          {windows ? (
            <>
              <h3>Install Koeji for Windows</h3>
              <p>
                Run the <a href={downloads.windows}>x64 installer</a> and open Koeji from Start.
                Windows builds are unsigned. Check the <a href={downloads.checksums}>SHA256SUMS</a>{' '}
                and install the{' '}
                <a href="https://aka.ms/vs/17/release/vc_redist.x64.exe">Visual C++ x64 runtime</a>{' '}
                if needed.
              </p>
            </>
          ) : (
            <LinuxInstall arch={arch} onToggle={() => setArch((value) => !value)} />
          )}
        </li>
        <li>
          <h3>Choose a speech model</h3>
          <p>
            On the welcome screen, choose Local and select Whisper Base for a small first download.
            Or choose Cloud, pick a provider and add your API key. Select Next.
          </p>
        </li>
        <li>
          <h3>Pick a rewrite style</h3>
          <p>
            Start with Raw to keep your words as spoken. For Clean, Structured or Custom, confirm
            the rewrite model. Select Download &amp; finish or Finish setup.
          </p>
        </li>
        <li>
          <h3>Click into a text field</h3>
          <p>
            {windows ? 'Press Ctrl + Alt + K' : 'On X11, press Ctrl + Alt + K'} to start recording
            and again to paste your words.{' '}
            {!windows && 'On Wayland, follow the binding guide in Settings → Recording first.'}
          </p>
        </li>
      </ol>
    </section>
  )
}

const questions = [
  [
    'Is Koeji free?',
    'Yes. Download Koeji and use local models for free. If you connect a cloud provider, its own API pricing and usage limits apply.',
  ],
  [
    'Which computers can run Koeji?',
    'Koeji ships for Windows x64 and Linux x86_64, including an Arch package. Local models target processors with AVX2, FMA and F16C. You can run them on a CPU without a dedicated GPU.',
  ],
  [
    'Where does my audio go?',
    'Koeji buffers audio in memory. Local transcription keeps audio on your computer. Cloud transcription sends the recording to your chosen provider. Cloud rewriting sends text and instructions. A failed local request stays local.',
  ],
  [
    'Does Koeji save my transcripts?',
    'By default, Koeji keeps raw and final text in an unencrypted local database for 30 days. You can change the retention period or clear your history in Settings.',
  ],
  [
    'Can I change the keyboard shortcut?',
    'Yes. Open Settings → Recording to change the shortcut. On Wayland, use the binding guide there to connect your desktop shortcut to Koeji.',
  ],
  [
    'What if the text doesn’t appear?',
    'Refocus the field and choose Retry, or use Copy to paste it yourself. If a rewrite fails, the original transcript is still available.',
  ],
]

function FAQ() {
  return (
    <section className="wrap two" id="faq">
      <div>
        <div className="eyebrow">FAQ</div>
        <h2>
          Common <br />
          <em>questions.</em>
        </h2>
      </div>
      <div>
        {questions.map(([q, a]) => (
          <details key={q}>
            <summary>
              {q}
              <Plus size={19} />
            </summary>
            <p>{a}</p>
          </details>
        ))}
      </div>
    </section>
  )
}

export function Guide() {
  return (
    <>
      <section id="how" className="wrap two">
        <div>
          <div className="eyebrow">How it works</div>
          <h2>
            From voice <br />
            to <em>inbox.</em>
          </h2>
          <p>
            Place your cursor in an email, note or chat. Press the shortcut, say what’s on your
            mind, then press it again. Koeji transcribes your words, applies your chosen edits and
            pastes the result.
          </p>
          <div className="shortcut">
            <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>K</kbd>
          </div>
        </div>
        <div className="stage">
          <DictationDemo />
        </div>
      </section>
      <Features />
      <Setup />
      <FAQ />
      <section className="close">
        <h2>
          Give your keyboard <em>a break.</em>
        </h2>
        <DownloadButton />
      </section>
    </>
  )
}
