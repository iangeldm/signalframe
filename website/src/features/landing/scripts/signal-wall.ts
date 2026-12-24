import {
  BoxGeometry,
  Group,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  Plane,
  PlaneGeometry,
  Raycaster,
  Scene,
  ShaderMaterial,
  Vector2,
  Vector3,
  WebGLRenderer
} from "three"

/**
 * The hero scene: two canvases, 16:9 and 9:16, made of one cube per pixel.
 * In standby they show the SignalFrame logo; live, the demo scene of the app
 * in relief, with the horizontal canvas giving off the vertical one.
 */

const ROWS = 72
const WIDE = 128
const TALL = 40
const CELL = 0.1

/** Rectangles of public/icon.svg, on its 708 x 421 grid. */
const LOGO_WIDTH = 708
const LOGO_HEIGHT = 421
type Rect = [x: number, y: number, w: number, h: number]
const OUTER: Rect[] = [
  [93, 0, 67, 41],
  [62, 40, 56, 37],
  [31, 76, 53, 38],
  [1, 113, 46, 195],
  [31, 308, 53, 37],
  [62, 344, 56, 37],
  [93, 380, 67, 41]
]
const INNER: Rect[] = [
  [205, 70, 48, 43],
  [169, 108, 45, 42],
  [138, 145, 44, 132],
  [169, 272, 45, 42],
  [205, 308, 48, 43]
]
const CORE: Rect[] = [
  [322, 145, 65, 132],
  [290, 180, 128, 63]
]

const inside = (rects: Rect[], x: number, y: number) =>
  rects.some(([rx, ry, w, h]) => x >= rx && x < rx + w && y >= ry && y < ry + h)

/** 0 empty, 1 red, 2 white. */
function logoAt(col: number, row: number, cols: number): number {
  const scale = LOGO_WIDTH / (cols * 0.54)
  const x = (col + 0.5 - cols / 2) * scale + LOGO_WIDTH / 2
  const y = (ROWS / 2 - row - 0.5) * scale + LOGO_HEIGHT / 2
  const mirrored = Math.min(x, LOGO_WIDTH - x)
  if (inside(CORE, x, y) || inside(OUTER, mirrored, y)) return 1
  return inside(INNER, mirrored, y) ? 2 : 0
}

const vertexShader = /* glsl */ `
  attribute vec2 aCell;   // 0..1 inside its canvas
  attribute float aWall;  // 0 horizontal, 1 vertical
  attribute float aLogo;
  attribute float aRand;
  uniform float uTime, uLive, uSplit, uPortrait;
  uniform vec2 uPointer;
  uniform float uPointerOn;
  uniform vec3 uTallAt;
  uniform float uTextEdge;
  uniform float uTallScale;
  varying vec3 vColor;

  float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

  // Stepped ridge line, so mountains read as pixels.
  float ridge(float x, float seed) {
    return sin(x * 1.7 + seed) * .5 + sin(x * 3.9 + seed * 2.3) * .28
      + abs(fract(x * .9 + seed) - .5) * .5;
  }

  // Returns the color; w is how far the pixel comes out of the canvas.
  vec4 picture(vec2 p, float wide) {
    float x = (p.x - .5) * wide;
    float t = uTime * .09;
    vec3 sky = mix(vec3(.72, .16, .17), vec3(.31, .07, .23), smoothstep(.36, .62, p.y));
    sky = mix(sky, vec3(.075, .04, .13), smoothstep(.55, .98, p.y));
    vec4 c = vec4(sky, 0.);

    float star = step(.988, hash(floor(aCell * vec2(200., 173.)) + aWall * 7.));
    c.rgb += star * step(.6, p.y) * (.45 + .4 * sin(uTime * 2. + aRand * 40.));

    vec2 sun = vec2(x - mix(.32, .0, aWall), p.y - .55);
    if (length(sun) < .15) c = vec4(1., .82, .58, .32);

    if (p.y < .43 + .11 * ridge(x * 1.5 + t, 1.4)) c = vec4(.52, .12, .2, .55);
    if (p.y < .31 + .09 * ridge(x * 1.9 + t * 2., 4.1)) c = vec4(.3, .075, .18, 1.);
    if (p.y < .2 + .06 * ridge(x * 2.4 + t * 3.4, 2.2)) c = vec4(.14, .04, .1, 1.5);

    // Lower panel with a red line and the voice level, as in the app's demo.
    if (p.y < .125) {
      c = vec4(vec3(.05), 1.75);
      float bar = floor(aCell.x * mix(43., 14., aWall));
      float level = .02 + .075 * abs(sin(uTime * 3.1 + bar * 1.7) * sin(uTime * 1.3 + bar * .6));
      float gap = step(.34, fract(aCell.x * mix(43., 14., aWall)));
      if (p.y < level && gap > .5) c = vec4(.96, .96, .96, 2.05);
    }
    if (p.y > .118 && p.y < .14) c = vec4(.9, .045, .085, 1.95);
    return c;
  }

  void main() {
    float wide = mix(1.7778, .5555, aWall);
    vec2 local = (aCell - .5) * vec2(wide, 1.);
    float radius = length(local);

    // Going live spreads from the center dot of the logo.
    float on = clamp((uLive * 1.75 - radius - aRand * .12) * 6., 0., 1.);
    float front = on * (1. - on) * 4.;

    vec3 off = vec3(.05) + .025 * aRand;
    float breath = .82 + .18 * sin(uTime * 2.2 - radius * 7.);
    vec3 mark = aLogo > 1.5 ? vec3(1.12) : vec3(1.05, .04, .07);
    vec3 idle = aLogo > .5 ? mark * breath : off;
    float idleZ = aLogo > .5 ? .55 + .22 * breath : 0.;

    vec4 pic = picture(aCell, wide);
    vec3 color = mix(idle, pic.rgb, on);
    float z = mix(idleZ, pic.a, on);

    // Signal rings.
    float age = fract(uTime / 4.2);
    float ring = exp(-pow((radius - age * 1.35) * 15., 2.)) * (1. - age);
    z += ring * .55 + front * 1.5;
    color += ring * mix(.05, .16, on) + front * vec3(.95, .1, .12);

    vec2 toPointer = local * float(${ROWS}) * ${CELL} - uPointer;
    float touch = exp(-dot(toPointer, toPointer) * 1.6) * uPointerOn * (1. - aWall);
    z += touch * .9;
    color += touch * .13;

    // The horizontal canvas breaks into loose pixels next to the headline.
    float edge = mix(aCell.x, aCell.y, uPortrait);
    float hold = mix(smoothstep(.02 + aRand * .34, .1 + aRand * .42, edge), 1., aWall);
    float drift = 1. - hold;
    float loose = fract(aRand * 9. + uTime * .06 * (1. + aRand));
    float size = mix((1. - loose) * step(.8, fract(aRand * 57.)) * .75, 1., hold);

    vec3 at = vec3(local * float(${ROWS}) * ${CELL}, 0.);
    vec3 away = mix(vec3(-1., .12, .0), vec3(.05, -.6, .0), uPortrait);
    at += away * drift * loose * 2.6;
    // Loose pixels stop before the text, which needs a black background.
    vec4 seen = projectionMatrix * modelViewMatrix * vec4(at, 1.);
    float margin = mix(seen.x, seen.y, uPortrait) / seen.w - uTextEdge;
    size *= mix(smoothstep(0., mix(.3, .16, uPortrait), margin), 1., aWall);
    vec3 cube = position * vec3(.88, .88, 1.) * ${CELL} * size;
    float depth = z + .1;
    // Each cube grows from the back of the canvas to its height.
    cube.z = (position.z + .5) * depth * size;
    at += cube;

    if (aWall > .5) {
      float s = uTallScale * mix(.2, 1., uSplit);
      at = mix(vec3(uTallAt.x * .4, 0., 0.), uTallAt, uSplit) + at * s;
      if (uSplit < .01) at *= 0.;
    }

    float light = normal.z > .5 ? 1. : (abs(normal.x) > .5 ? .5 : .34);
    vColor = color * light;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(at, 1.);
  }
`

const fragmentShader = /* glsl */ `
  varying vec3 vColor;
  void main() { gl_FragColor = vec4(vColor, 1.); }
`

function createGeometry() {
  const count = (WIDE + TALL) * ROWS
  const cell = new Float32Array(count * 2)
  const wall = new Float32Array(count)
  const logo = new Float32Array(count)
  const rand = new Float32Array(count)
  let i = 0

  for (const [index, cols] of [WIDE, TALL].entries()) {
    for (let row = 0; row < ROWS; row++) {
      for (let col = 0; col < cols; col++) {
        cell.set([(col + 0.5) / cols, (row + 0.5) / ROWS], i * 2)
        wall[i] = index
        logo[i] = logoAt(col, row, cols)
        rand[i] = Math.random()
        i++
      }
    }
  }

  const box = new BoxGeometry(1, 1, 1)
  const geometry = new InstancedBufferGeometry()
  geometry.index = box.index
  geometry.setAttribute("position", box.getAttribute("position"))
  geometry.setAttribute("normal", box.getAttribute("normal"))
  geometry.setAttribute("aCell", new InstancedBufferAttribute(cell, 2))
  geometry.setAttribute("aWall", new InstancedBufferAttribute(wall, 1))
  geometry.setAttribute("aLogo", new InstancedBufferAttribute(logo, 1))
  geometry.setAttribute("aRand", new InstancedBufferAttribute(rand, 1))
  geometry.instanceCount = count
  return geometry
}

export interface SignalWall {
  /** 0 to 1, animated from outside. */
  state: { live: number; split: number }
  setRunning: (running: boolean) => void
  render: () => void
}

/** Throws if WebGL isn't available. */
export function createSignalWall(
  canvas: HTMLCanvasElement,
  { still, heading }: { still: boolean; heading: HTMLElement }
): SignalWall {
  const renderer = new WebGLRenderer({
    canvas,
    antialias: true,
    powerPreference: "high-performance"
  })
  renderer.setClearColor(0x000000)

  const uniforms = {
    uTime: { value: still ? 6 : 0 },
    uLive: { value: 0 },
    uSplit: { value: 0 },
    uPortrait: { value: 0 },
    uPointer: { value: new Vector2() },
    uPointerOn: { value: 0 },
    uTallAt: { value: new Vector3() },
    uTallScale: { value: 1 },
    uTextEdge: { value: -1 }
  }
  const mesh = new Mesh(
    createGeometry(),
    new ShaderMaterial({ uniforms, vertexShader, fragmentShader })
  )
  mesh.frustumCulled = false

  const wall = new Group()
  wall.add(mesh)
  // White border and black back, so the vertical canvas reads as its own.
  const plane = new PlaneGeometry(1, 1)
  const border = new Mesh(plane, new MeshBasicMaterial({ color: 0xf5f5f5 }))
  const back = new Mesh(plane, new MeshBasicMaterial({ color: 0x000000 }))
  wall.add(border, back)

  const scene = new Scene()
  scene.add(wall)
  const camera = new PerspectiveCamera(32, 1, 0.1, 100)

  const state = { live: 0, split: 0 }
  const tilt = new Vector2()
  const tiltTarget = new Vector2()
  const base = { x: 0, y: 0 }
  let pointerTarget = 0
  let last = 0
  let frame = 0

  function layout() {
    const { clientWidth: width, clientHeight: height } = canvas
    if (!width || !height) return
    const portrait = width / height < 1
    renderer.setPixelRatio(Math.min(devicePixelRatio, 1.75))
    renderer.setSize(width, height, false)
    camera.aspect = width / height
    uniforms.uPortrait.value = portrait ? 1 : 0

    if (portrait) {
      camera.position.set(0, 0, 17)
      const top =
        heading.getBoundingClientRect().top - canvas.getBoundingClientRect().top
      uniforms.uTextEdge.value = 1 - (top / height) * 2
      // Follows the headline, whose height changes with the language.
      const shift = (uniforms.uTextEdge.value - 0.336) * 4.87
      wall.position.set(-0.3, 2.9 + Math.max(shift, -1.2), 0)
      wall.scale.setScalar(Math.min(1, camera.aspect * 1.05))
      base.x = 0.1
      base.y = -0.38
      uniforms.uTallAt.value.set(3.6, -0.4, 2.4)
      uniforms.uTallScale.value = 0.56
    } else {
      camera.position.set(0, 0, 14)
      wall.position.set(camera.aspect * 1.75, 0.55, 0)
      wall.scale.setScalar(1)
      base.x = 0.1
      base.y = -0.5
      uniforms.uTallAt.value.set(-0.35, -0.55, 3)
      uniforms.uTallScale.value = 0.52
      // The text column: 480px from the left margin of the page.
      const left = Math.max(0, (width - 1320) / 2) + 48
      uniforms.uTextEdge.value = ((left + 470) / width) * 2 - 1
    }
    camera.updateProjectionMatrix()
    render()
  }

  function render() {
    uniforms.uLive.value = state.live
    uniforms.uSplit.value = state.split
    const size = uniforms.uTallScale.value * (0.2 + 0.8 * state.split)
    const at = uniforms.uTallAt.value
    border.visible = back.visible = state.split >= 0.01
    back.position.set(
      at.x * (0.4 + 0.6 * state.split),
      at.y * state.split,
      at.z * state.split - 0.02
    )
    border.position.copy(back.position).z -= 0.02
    back.scale.set(TALL * CELL * size + 0.06, ROWS * CELL * size + 0.06, 1)
    border.scale.set(back.scale.x + 0.05, back.scale.y + 0.05, 1)
    wall.rotation.set(base.x + tilt.y, base.y + tilt.x, 0)
    renderer.render(scene, camera)
  }

  function tick(now: number) {
    const delta = Math.min((now - last) / 1000, 0.05)
    last = now
    uniforms.uTime.value += delta
    const ease = 1 - Math.exp(-delta * 5)
    tilt.lerp(tiltTarget, ease)
    uniforms.uPointerOn.value +=
      (pointerTarget - uniforms.uPointerOn.value) * ease
    render()
    frame = requestAnimationFrame(tick)
  }

  if (!still) {
    const raycaster = new Raycaster()
    const surface = new Plane()
    const mouse = new Vector2()
    const hit = new Vector3()
    const normal = new Vector3()

    window.addEventListener(
      "pointermove",
      (event) => {
        if (event.pointerType === "touch" || !frame) return
        const box = canvas.getBoundingClientRect()
        mouse.set(
          ((event.clientX - box.left) / box.width) * 2 - 1,
          1 - ((event.clientY - box.top) / box.height) * 2
        )
        tiltTarget.set(mouse.x * 0.07, -mouse.y * 0.05)
        raycaster.setFromCamera(mouse, camera)
        normal.set(0, 0, 1).applyQuaternion(wall.quaternion)
        surface.setFromNormalAndCoplanarPoint(normal, wall.position)
        const found = raycaster.ray.intersectPlane(surface, hit)
        pointerTarget = found ? 1 : 0
        if (found) {
          wall.worldToLocal(hit)
          uniforms.uPointer.value.set(hit.x, hit.y)
        }
      },
      { passive: true }
    )
    document.documentElement.addEventListener("pointerleave", () => {
      pointerTarget = 0
      tiltTarget.set(0, 0)
    })
  }

  new ResizeObserver(layout).observe(canvas)
  layout()

  return {
    state,
    render,
    setRunning(running) {
      if (still || running === Boolean(frame)) return
      if (running) {
        last = performance.now()
        frame = requestAnimationFrame(tick)
      } else {
        cancelAnimationFrame(frame)
        frame = 0
      }
    }
  }
}
