import { useState } from 'react'
import { Check, LoaderCircle, Mic, Paperclip, RotateCcw, Send } from 'lucide-react'
import { Kbd, Stage, States, Stream, Text, Window, type Act } from './kit'
import './dictation.css'

const speech = '“Can we, um, move our coffee to Friday at ten? I’ll bring the sketches for the studio.”'
const clean = 'Can we move our coffee to Friday at 10? I’ll bring the sketches for the studio.'
const wordCount = speech.split(' ').length
const levels = [4, 8, 16, 10, 6, 13, 22, 12, 8, 18, 11, 5, 9, 6, 4]

type Scene = {
  phase: 'start' | 'listening' | 'stop' | 'cleaning' | 'pasted'
  words: number
  down: boolean
}

const initial: Scene = { phase: 'start', words: 0, down: false }
const poster: Scene = { ...initial, phase: 'pasted' }

async function dictate(a: Act<Scene>) {
  await a.wait(1000)
  a.mark('start')
  a.put({ down: true })
  await a.wait(200)
  a.put({ phase: 'listening', down: false })
  await a.wait(300)
  a.mark('speech')
  for (let words = 1; words <= wordCount; words++) {
    a.put({ words })
    await a.wait(words === 3 || words === 10 ? 530 : 290)
  }
  await a.wait(550)
  a.mark('stop')
  a.put({ phase: 'stop' })
  await a.wait(750)
  a.put({ down: true })
  await a.wait(200)
  a.mark('clean')
  a.put({ phase: 'cleaning', down: false })
  await a.wait(1000)
  a.mark('paste')
  a.put(poster)
}

function Recording({ phase, down }: Scene) {
  const keys = <Kbd keys={['Ctrl', 'Alt', 'K']} data-down={down || undefined} />
  return (
    <div className="kd-capsule">
      <States value={phase} states={{
        start: <><Mic size={16} />{keys}</>,
        listening: <>
          <Mic size={16} />
          <span className="kd-levels">
            {levels.map((height, index) => (
              <i key={index} style={{ height, animationDelay: index * -0.19 + 's' }} />
            ))}
          </span>
        </>,
        stop: <><span className="kd-stop" />{keys}</>,
        cleaning: <><LoaderCircle className="kd-loader" size={16} />Cleaning up</>,
        pasted: <><Check size={16} />Text pasted</>,
      }} />
    </div>
  )
}

export default function DictationDemo() {
  const [replay, setReplay] = useState(0)
  return (
    <div className="koeji-demo">
      <div role="img" aria-label={`Press Ctrl Alt K to dictate. Press it again to paste the cleaned message, “${clean}”`}>
        <Stage key={replay} initial={initial} poster={poster} script={dictate}>
          {scene => (
            <>
              <Window title="New message" toolbar={
                <span className="kd-tools"><Paperclip size={16} /><Send size={16} /></span>
              }>
                <div className="kd-mail">
                  <div className="kd-header"><span>To</span><Text>Maya Chen</Text></div>
                  <div className="kd-header"><span>Subject</span><Text>Coffee this week</Text></div>
                  <div className="kd-body" data-pasted={scene.phase === 'pasted' || undefined}>
                    <Text>Hi Maya,</Text>
                    <div className="kd-draft">
                      <div className="kd-speech" data-start={scene.phase === 'start' || undefined}>
                        <Stream text={speech} count={scene.words} />
                      </div>
                      <div className="kd-clean"><Text wrap>{clean}</Text></div>
                    </div>
                  </div>
                </div>
                <Recording {...scene} />
              </Window>
            </>
          )}
        </Stage>
      </div>
      <button className="kd-replay" type="button" aria-label="Replay email demo"
        onClick={() => setReplay(value => value + 1)}>
        <RotateCcw size={16} />
      </button>
    </div>
  )
}
