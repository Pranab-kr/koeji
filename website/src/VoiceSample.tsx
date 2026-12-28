import { useRef, useState, type CSSProperties } from 'react'
import { Check, Copy, Mic, Pause, Play, RotateCcw } from 'lucide-react'
import { DownloadButton } from './Download'

const transcript = 'Hey, let’s meet at 4. Can you bring the sketches?'
const cues: [number, string][] = [
  [0, 'Hey,'],
  [0.68, 'um,'],
  [1.4, 'let’s'],
  [1.62, 'meet'],
  [1.85, 'at'],
  [1.96, 'three.'],
  [2.7, 'Actually,'],
  [3.35, 'make'],
  [3.6, 'that'],
  [3.8, 'four.'],
  [4.43, 'Can'],
  [4.6, 'you'],
  [4.74, 'bring'],
  [4.96, 'the'],
  [5.12, 'sketches?'],
]
const levels = [
  6, 10, 17, 12, 8, 14, 26, 19, 32, 25, 13, 8, 6, 12, 17, 10, 21, 27, 16, 11, 6, 11, 15, 25, 34, 21,
  16, 26, 18, 9, 6, 10, 18, 12, 9, 6,
]

export function VoiceSample() {
  const player = useRef<HTMLAudioElement>(null)
  const [time, setTime] = useState(0)
  const [state, setState] = useState<'idle' | 'playing' | 'paused' | 'done' | 'failed'>('idle')
  const [copied, setCopied] = useState(false)
  const playing = state === 'playing'
  const playingSample = playing || state === 'paused'
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(transcript)
      setCopied(true)
      setTimeout(() => setCopied(false), 1800)
    } catch {
      const range = document.createRange()
      range.selectNodeContents(document.getElementById('sample-text')!)
      window.getSelection()?.removeAllRanges()
      window.getSelection()?.addRange(range)
    }
  }

  function toggle() {
    const audio = player.current!
    if (playing) audio.pause()
    else {
      if (audio.ended) audio.currentTime = 0
      setTime(audio.currentTime)
      audio.play().catch(() => setState('failed'))
    }
  }
  const label = playing
    ? 'Pause demo'
    : state === 'paused'
      ? 'Resume demo'
      : state === 'done'
        ? 'Replay demo'
        : 'Play demo'
  return (
    <>
      <div className="actions">
        <DownloadButton />
        <button className="play" onClick={toggle}>
          {playing ? (
            <Pause size={16} fill="currentColor" />
          ) : state === 'done' ? (
            <RotateCcw size={17} />
          ) : (
            <Play size={16} fill="currentColor" />
          )}
          {label}
        </button>
      </div>
      <div className="sample">
        <audio
          ref={player}
          src={import.meta.env.BASE_URL + 'sketches.mp3'}
          preload="none"
          onPlay={() => setState('playing')}
          onPause={(e) => !e.currentTarget.ended && setState('paused')}
          onEnded={() => setState('done')}
          onTimeUpdate={(e) => setTime(e.currentTarget.currentTime)}
        />
        <button
          className="recorder"
          aria-label={label + ' audio'}
          onClick={toggle}
          data-state={state}
        >
          <span className="mic">{state === 'done' ? <Check size={18} /> : <Mic size={18} />}</span>
          <span className="wave" aria-hidden="true">
            {levels.map((h, i) => (
              <i
                key={i}
                style={
                  {
                    height: h * 0.84,
                    '--beat': i,
                    '--tempo': ((i % 6) + 5) * 0.13 + 's',
                  } as CSSProperties
                }
              />
            ))}
          </span>
          <span className="time">0:0{playingSample ? Math.floor(time) : 6}</span>
        </button>
        <div className="paper" data-cleaned={state === 'done' || undefined}>
          <span id="sample-text">
            {playingSample
              ? cues
                  .filter(([at]) => time >= at)
                  .map(([, word]) => word)
                  .join(' ')
              : transcript}
          </span>
          {!playingSample && (
            <button onClick={copy} aria-label={copied ? 'Copied' : 'Copy example text'}>
              {copied ? <Check size={16} /> : <Copy size={16} />}
            </button>
          )}
        </div>
        <span className="sr" role="status">
          {copied ? 'Copied' : state === 'done' ? 'Cleaned transcript. ' + transcript : ''}
        </span>
        {state === 'failed' && (
          <span role="alert">Audio unavailable. Showing the example transcript.</span>
        )}
      </div>
    </>
  )
}
