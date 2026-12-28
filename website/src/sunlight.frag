#version 300 es
precision highp float;

in vec2 uv;
uniform float seconds;
uniform float breeze;
uniform vec2 resolution;
uniform vec3 pointer;
uniform vec3 echoes[4];
out vec4 color;

float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * vec3(.1031, .1030, .0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
  vec2 cell = floor(p);
  vec2 f = fract(p);
  f = f*f*(3. - 2.*f);
  return mix(
    mix(hash(cell), hash(cell + vec2(1,0)), f.x),
    mix(hash(cell + vec2(0,1)), hash(cell + vec2(1)), f.x),
    f.y
  );
}

// Shade a moving wavefront using its slope toward the upper-right sun.
// Distances in CSS pixels keep the rings round at every aspect ratio.
vec2 echo(vec2 p, vec3 source) {
  float age = seconds - source.z;
  if (age < 0. || age > 1.32) return vec2(0.);
  vec2 delta = (p - source.xy) * resolution;
  float r = length(delta);
  float radius = 9. + 166. * (1. - exp(-age * 1.65));
  float d = (r - radius) / (2.1 + age * 2.);
  if (abs(d) > 4.) return vec2(0.);
  float incidence = dot(delta / max(r, 1.), vec2(.71,-.71));
  float falloff = smoothstep(0.,.09,age) * (1. - smoothstep(.12,1.32,age));
  float crest = exp(-d*d) + .25 * exp(-pow(abs(d+3.1), 2.));
  float trough = exp(-pow(abs(d-1.8), 2.));
  return vec2(crest, trough) * falloff * (.19 + .81 * incidence * incidence);
}

void main() {
  // The hill line sits in the lower third. Compress the noise in depth
  // to give the drifting pools of light a ground plane.
  vec2 p = vec2(uv.x, 1. - uv.y);
  float t = seconds * .13;
  float land = smoothstep(.62, .83, p.y);
  vec2 field = vec2(p.x * 5. - t, 2. / max(.2, p.y - .46));
  float clouds = .68 * noise(field) + .32 * noise(field*2.7 + t*.3);
  float shadow = smoothstep(.45, .8, clouds) * land;

  // Light radiates from a break in the clouds on the right.
  vec2 ray = p - vec2(.947 + breeze*.014, .065);
  float angle = atan(-ray.x, max(.01,ray.y));
  float fan = smoothstep(.04,.41,angle) * (1. - smoothstep(.54,1.04,angle));
  float bands = noise(vec2(angle*15. + sin(t)*.56, t*.58)) * .7
              + noise(vec2(angle*63. + t, t*.4)) * .3;
  float shaft = fan * smoothstep(.35,.86,bands) * smoothstep(.03,.27,ray.y)
              * (1. - smoothstep(.5,1.1,ray.y));
  float glow = 1. - smoothstep(0.,.32,length(ray));
  float warmth = .09*glow + .17*shaft + .07*(1.-shadow)*land;

  vec2 waves = vec2(0.);
  for (int i=0; i<4; i++) waves += echo(p, echoes[i]);
  float cursor = length((p - pointer.xy) * resolution);
  float halo = (1. - smoothstep(0., 155., cursor)) * pointer.z;
  float light = min(.63, waves.x*.6 + halo*.35);
  float dust = (hash(gl_FragCoord.xy) - .5) / 255.;
  float shade = .12*shadow + min(.08, waves.y*.045);
  vec3 sun = vec3(1.,.94,.69);
  vec3 cool = vec3(.04,.24,.29);
  // Premultiplied alpha lets the artwork remain the static CSS background.
  color = vec4(sun*warmth + cool*shade, warmth + shade);
  color = mix(color, vec4(1.,.995,.93,1.), light);
  color.rgb = clamp(color.rgb + dust, vec3(0.), vec3(color.a));
}
