import { useEffect, useRef } from 'react'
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
  let target = 0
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
  })
  resize.observe(canvas)

  function track(event: PointerEvent) {
    if (event.pointerType === 'mouse') target = (event.clientX / window.innerWidth) * 2 - 1
  }
  const draw = (now: number) => {
    frame = requestAnimationFrame(draw)
    const elapsed = (now - start) / 1000
    if (now - last < (elapsed < 2.2 ? 32 : 66)) return
    last = now
    wind += (target - wind) * 0.08
    gl.uniform1f(seconds, elapsed)
    gl.uniform1f(breeze, wind)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
  const visibility = new IntersectionObserver(([entry]) => {
    cancelAnimationFrame(frame)
    if (entry.isIntersecting) frame = requestAnimationFrame(draw)
  })
  visibility.observe(canvas)
  window.addEventListener('pointermove', track)
  return () => {
    cancelAnimationFrame(frame)
    window.removeEventListener('pointermove', track)
    visibility.disconnect()
    resize.disconnect()
    gl.deleteProgram(program)
  }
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
          stop = sunlight(surface)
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
    </div>
  )
}
