import gsap from "gsap"
import { $, $$, on, onVisible } from "@/libs/dom"
import { getLocale, translator } from "@/libs/i18n"
import type { SignalWall } from "./signal-wall"

const tr = translator(getLocale(location.pathname))
const HOLD_SECONDS = 0.9

/** Same gesture as the app: hold to go live, hold to stop. */
export async function startHero() {
  const hero = $("[data-hero]")
  const button = $<HTMLButtonElement>("[data-hold]", hero)
  const labels = $$("[data-hold-label]", hero)
  const status = $("[data-status]", hero)
  const clock = $("[data-clock]", hero)
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches

  let wall: SignalWall
  try {
    const { createSignalWall } = await import("./signal-wall")
    wall = createSignalWall($<HTMLCanvasElement>("[data-wall]", hero), {
      still,
      heading: $("h1", hero)
    })
  } catch {
    // The still picture under the canvas stays in place.
    hero.dataset.fallback = ""
    return
  }

  let live = false
  let touched = false
  let since = 0
  const hold = { value: 0 }
  const paintHold = () =>
    button.style.setProperty("--hold", `${hold.value * 100}%`)

  function setLive(next: boolean) {
    live = next
    hero.dataset.live = String(live)
    status.textContent = live
      ? tr("Live demo", "Demo en directo")
      : tr("Standby", "En espera")
    labels.forEach((label) => {
      label.textContent = live
        ? tr("Hold to stop", "Mantén para detener")
        : tr("Hold to go live", "Mantén para emitir")
    })
    since = performance.now()
    clock.textContent = "00:00"

    if (still) {
      Object.assign(wall.state, { live: Number(live), split: Number(live) })
      wall.render()
      return
    }
    gsap.killTweensOf(wall.state)
    gsap.to(wall.state, {
      live: Number(live),
      duration: live ? 2.2 : 1,
      ease: live ? "power2.out" : "power3.in"
    })
    gsap.to(wall.state, {
      split: Number(live),
      duration: live ? 1.6 : 0.7,
      delay: live ? 0.9 : 0,
      ease: live ? "expo.out" : "power3.in"
    })
  }

  function press() {
    gsap.killTweensOf(hold)
    gsap.to(hold, {
      value: 1,
      duration: HOLD_SECONDS * (1 - hold.value),
      ease: "none",
      onUpdate: paintHold,
      onComplete() {
        setLive(!live)
        release()
      }
    })
  }

  function release() {
    gsap.killTweensOf(hold)
    gsap.to(hold, {
      value: 0,
      duration: 0.35,
      ease: "power3.out",
      onUpdate: paintHold
    })
  }

  const isHoldKey = (event: KeyboardEvent) =>
    event.key === " " || event.key === "Enter"
  let held = false
  const down = () => {
    touched = true
    if (held) return
    held = true
    press()
  }
  const up = () => {
    if (!held) return
    held = false
    release()
  }

  on(button, "pointerdown", (event) => {
    if (event.button === 0) down()
  })
  on(button, "keydown", (event) => {
    if (!isHoldKey(event)) return
    event.preventDefault()
    down()
  })
  on(button, "keyup", (event) => {
    if (isHoldKey(event)) up()
  })
  on(window, "pointerup", up)
  on(window, "pointercancel", up)
  on(button, "blur", up)
  on(button, "contextmenu", (event) => event.preventDefault())
  // Assistive technology sends a click without a pointer: there is no holding.
  on(button, "click", (event) => {
    if (event.detail === 0 && !held) {
      touched = true
      setLive(!live)
    }
  })

  let visible = true
  const update = () => wall.setRunning(visible && !document.hidden)
  onVisible(hero, (next) => {
    visible = next
    update()
  })
  document.addEventListener("visibilitychange", update)

  setInterval(() => {
    if (!live) return
    const seconds = Math.floor((performance.now() - since) / 1000)
    clock.textContent = [Math.floor(seconds / 60), seconds % 60]
      .map((n) => String(n).padStart(2, "0"))
      .join(":")
  }, 1000)

  button.disabled = false
  if (still) return setLive(true)

  // The button shows its own gesture once, unless someone gets there first.
  setTimeout(() => {
    if (!touched) press()
  }, 1500)
}
