import { useEffect, useRef, type CSSProperties } from 'react'
import fragment from './sunlight.frag?raw'
import './motion.css'

const vertex = `#version 300 es
  out vec2 uv;
  void main() {
    uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(uv * 2. - 1., 0., 1.);
  }`

function sunlight(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext('webgl2', {
    alpha: true,
    depth: false,
    antialias: false,
    powerPreference: 'low-power',
    failIfMajorPerformanceCaveat: true,
  })
  const program = gl?.createProgram()
  if (!gl || !program) return

  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)
    if (!shader) {
      gl.deleteProgram(program)
      return
    }
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
    gl.deleteShader(shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program)
    return
  }

  gl.useProgram(program)
  const seconds = gl.getUniformLocation(program, 'seconds')
  const breeze = gl.getUniformLocation(program, 'breeze')
  const resolution = gl.getUniformLocation(program, 'resolution')
  const pointer = gl.getUniformLocation(program, 'pointer')
  const echoes = gl.getUniformLocation(program, 'echoes[0]')
  const trail = new Float32Array(4 * 3).fill(-10)
  let x = 0.5
  let y = 0.5
  let inside = false
  let intensity = 0
  let wind = 0
  let frame = 0
  let last = 0
  const start = performance.now()
  const resize = new ResizeObserver(() => {
    // The soft lighting pass needs only a fraction of the screen resolution.
    const scale = Math.min(0.6, 820 / canvas.clientWidth, 640 / canvas.clientHeight)
    canvas.width = Math.round(canvas.clientWidth * scale)
    canvas.height = Math.round(canvas.clientHeight * scale)
    gl.viewport(0, 0, canvas.width, canvas.height)
    gl.uniform2f(resolution, canvas.clientWidth, canvas.clientHeight)
    trail.fill(-10)
  })
  resize.observe(canvas)

  const hero = canvas.closest<HTMLElement>('.hero')!
  function track(event: PointerEvent) {
    if (event.pointerType !== 'mouse') return
    const rect = canvas.getBoundingClientRect()
    x = (event.clientX - rect.left) / rect.width
    y = (event.clientY - rect.top) / rect.height
    inside = true
    const time = (performance.now() - start) / 1000
    const distance = Math.hypot((x - trail[0]) * rect.width, (y - trail[1]) * rect.height)
    if (time - trail[2] < 0.14 || distance < 32) return
    // Each crest stays where it was emitted as the pointer travels.
    trail.copyWithin(3, 0)
    trail.set([x, y, time])
  }
  function leave() {
    inside = false
  }
  const draw = (now: number) => {
    frame = requestAnimationFrame(draw)
    const elapsed = (now - start) / 1000
    const moving = elapsed - trail[2] < 1.35
    if (now - last < (moving ? 15 : elapsed < 2.2 ? 32 : 66)) return
    const ease = 1 - Math.exp((last - now) / 150)
    last = now
    intensity += (Number(inside) - intensity) * ease
    wind += ((inside ? x * 2 - 1 : 0) - wind) * ease * 0.25
    gl.uniform3f(pointer, x, y, intensity)
    gl.uniform3fv(echoes, trail)
    gl.uniform1f(seconds, elapsed)
    gl.uniform1f(breeze, wind)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  const visibility = new IntersectionObserver(([entry]) => {
    cancelAnimationFrame(frame)
    if (entry.isIntersecting) frame = requestAnimationFrame(draw)
  })
  visibility.observe(canvas)
  hero.addEventListener('pointermove', track)
  hero.addEventListener('pointerleave', leave)
  window.addEventListener('blur', leave)
  return () => {
    cancelAnimationFrame(frame)
    hero.removeEventListener('pointermove', track)
    hero.removeEventListener('pointerleave', leave)
    window.removeEventListener('blur', leave)
    visibility.disconnect()
    resize.disconnect()
    gl.deleteProgram(program)
  }
}

// Retain a local glow on machines that decline the WebGL context.
function fallback(canvas: HTMLCanvasElement) {
  const hero = canvas.closest<HTMLElement>('.hero')!
  function track(event: PointerEvent) {
    if (event.pointerType !== 'mouse') return
    const rect = canvas.getBoundingClientRect()
    canvas.style.setProperty('--x', event.clientX - rect.left + 'px')
    canvas.style.setProperty('--y', event.clientY - rect.top + 'px')
    canvas.classList.add('lit')
  }
  function leave() {
    canvas.classList.remove('lit')
  }
  canvas.classList.add('fallback')
  hero.addEventListener('pointermove', track)
  hero.addEventListener('pointerleave', leave)
  return () => {
    canvas.classList.remove('fallback', 'lit')
    hero.removeEventListener('pointermove', track)
    hero.removeEventListener('pointerleave', leave)
  }
}

function WaveReveal() {
  return (
    <svg className="wave-reveal" width="100%" height="100%">
      <defs>
        <mask id="voice-aperture" maskUnits="userSpaceOnUse" x="0" y="0" width="100%" height="100%">
          <rect width="100%" height="100%" fill="white" />
          {[1.5, 2.8, 4.6, 3.2, 6.2, 4, 2.6, 3.6, 1.6].map((height, index) => (
            <rect
              className="opening-bar"
              key={index}
              fill="black"
              style={
                {
                  '--column': index - 4,
                  '--height': height,
                  '--distance': Math.abs(index - 4),
                } as CSSProperties
              }
            />
          ))}
        </mask>
      </defs>
      <rect width="100%" height="100%" fill="#f9f9f2" mask="url(#voice-aperture)" />
    </svg>
  )
}

const seeds: {
  x: string
  y: string
  scale: number
  carry: number
  delay: number
  sway: number
  swayDelay: number
  near?: boolean
  desktopOnly?: boolean
}[] = [
  { x: '2%', y: '86%', scale: 1, carry: 16, delay: 0, sway: 3.9, swayDelay: 0 },
  { x: '8%', y: '68%', scale: 0.85, carry: 17.5, delay: -10, sway: 4.2, swayDelay: -2, desktopOnly: true },
  { x: '64%', y: '90%', scale: 1.22, carry: 15.5, delay: -7, sway: 3.7, swayDelay: -1, near: true },
  { x: '71%', y: '60%', scale: 0.9, carry: 16.8, delay: -3, sway: 4.1, swayDelay: -3 },
  { x: '16%', y: '94%', scale: 0.78, carry: 19, delay: -4, sway: 4.6, swayDelay: -0.6, desktopOnly: true },
  { x: '3%', y: '46%', scale: 0.95, carry: 17, delay: -5.5, sway: 4.3, swayDelay: -1.7 },
  { x: '14%', y: '36%', scale: 0.8, carry: 18.5, delay: -12.5, sway: 4.5, swayDelay: -2.3 },
  { x: '22%', y: '58%', scale: 1.08, carry: 15.2, delay: -8.2, sway: 3.5, swayDelay: -0.9, desktopOnly: true },
  { x: '32%', y: '78%', scale: 0.92, carry: 16.4, delay: -13.8, sway: 3.8, swayDelay: -2.9 },
  { x: '44%', y: '42%', scale: 0.76, carry: 19.5, delay: -6.4, sway: 4.8, swayDelay: -1.3, desktopOnly: true },
  { x: '52%', y: '66%', scale: 0.88, carry: 16, delay: -11.2, sway: 4.0, swayDelay: -2.1 },
  { x: '58%', y: '38%', scale: 1.02, carry: 17.2, delay: -2.2, sway: 3.6, swayDelay: -0.4 },
  { x: '66%', y: '50%', scale: 1.18, carry: 14.8, delay: -9.4, sway: 3.4, swayDelay: -1.8, near: true, desktopOnly: true },
  { x: '78%', y: '74%', scale: 0.96, carry: 15.8, delay: -14.2, sway: 4.1, swayDelay: -2.6, desktopOnly: true },
  { x: '82%', y: '42%', scale: 0.84, carry: 18, delay: -4.8, sway: 4.4, swayDelay: -1.1, desktopOnly: true },
  { x: '-1%', y: '60%', scale: 1.26, carry: 14.4, delay: -7.8, sway: 3.6, swayDelay: -2.4, near: true },
]

export function Meadow() {
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const surface = canvas.current!
    const reduced = matchMedia('(prefers-reduced-motion: reduce)')
    let stop: (() => void) | undefined
    let request = 0
    function update() {
      cancelAnimationFrame(request)
      stop?.()
      stop = undefined
      if (!reduced.matches)
        request = requestAnimationFrame(() => {
          stop = sunlight(surface) ?? fallback(surface)
        })
    }
    update()
    reduced.addEventListener('change', update)
    return () => {
      reduced.removeEventListener('change', update)
      cancelAnimationFrame(request)
      stop?.()
    }
  }, [])
  return (
    <div className="landscape" aria-hidden="true">
      <canvas ref={canvas} />
      <svg className="seeds" width="100%" height="100%">
        <defs>
          <g id="dandelion">
            <path d="M0 0 Q-1 6 -5 12" fill="none" stroke="#fff9d8" strokeWidth=".85" />
            <path d="M-4 10 Q-4 14 -8 15 Q-8 13 -4 10" fill="#a27636" />
            <g stroke="#fffef0" strokeWidth=".72" strokeLinecap="round">
              {Array.from({ length: 17 }, (_, i) => (
                <path
                  key={i}
                  transform={`rotate(${i * 11 - 88})`}
                  d={`M0 0 Q1 -3 0 -${6 + (i % 3)}`}
                  fill="none"
                />
              ))}
            </g>
          </g>
        </defs>
        {seeds.map((seed, index) => (
          <use
            key={index}
            href="#dandelion"
            x={seed.x}
            y={seed.y}
            className={[seed.near && 'near', seed.desktopOnly && 'desktop-only']
              .filter(Boolean)
              .join(' ') || undefined}
            style={
              {
                scale: String(seed.scale),
                animationDuration: `${seed.carry}s, ${seed.sway}s`,
                animationDelay: `${seed.delay}s, ${seed.swayDelay}s`,
              } as CSSProperties
            }
          />
        ))}
      </svg>
      <WaveReveal />
    </div>
  )
}
