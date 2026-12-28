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
        <use href="#dandelion" x="2%" y="86%" />
        <use href="#dandelion" x="8%" y="70%" />
        <use href="#dandelion" x="64%" y="92%" />
        <use href="#dandelion" x="71%" y="63%" />
        <use href="#dandelion" x="15%" y="98%" />
      </svg>
      <WaveReveal />
    </div>
  )
}
