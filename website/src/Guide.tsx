import { useState } from 'react'
import { BookOpen, Cloud, HardDrive, Plus } from 'lucide-react'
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

function Features() {
  const [style, select] = useState(1)
  return (
    <section id="features" className="wrap features">
      <div className="eyebrow">Features</div>
      <h2>
        One thought, <em>four ways.</em>
      </h2>
      <div className="switch" role="group" aria-label="Rewrite style">
        {styles.map(([name], i) => (
          <button key={name} aria-pressed={style === i} onClick={() => select(i)}>
            {name}
          </button>
        ))}
      </div>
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
  const windows = platform === 'windows'
  return (
    <section id="setup" className="wrap two">
      <div>
        <div className="eyebrow">Setup guide</div>
        <h2>
          Your first <br />
          <em>dictation.</em>
        </h2>
        <div className="switch" role="group" aria-label="Setup instructions">
          <button aria-pressed={windows} onClick={() => select('windows')}>
            <FaWindows /> Windows
          </button>
          <button aria-pressed={!windows} onClick={() => select('linux')}>
            <FaLinux /> Linux
          </button>
        </div>
      </div>
      <ol className="steps" aria-live="polite">
        <li>
          <h3>Install Koeji for {windows ? 'Windows' : 'Linux'}</h3>
          {windows ? (
            <p>
              Run the <a href={downloads.windows}>x64 installer</a> and open Koeji from Start.
              Windows builds are unsigned. Check the <a href={downloads.checksums}>SHA256SUMS</a>{' '}
              and install the{' '}
              <a href="https://aka.ms/vs/17/release/vc_redist.x64.exe">Visual C++ x64 runtime</a> if
              needed.
            </p>
          ) : (
            <p>
              Extract the <a href={downloads.linux}>x86_64 archive</a> with{' '}
              <code>tar --zstd -xf {downloads.linux.split('/').pop()}</code> and run{' '}
              <code>./koeji</code> in the extracted folder. See the{' '}
              <a href={linuxGuide}>Linux desktop guide</a> for dependencies and shortcuts.
            </p>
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
