// Progressive enhancement of the aggregate usage report; no events or identifiers
// are requested, stored, or inferred here. The server-rendered report works without JS.
(function () {
  "use strict";

  const reducedMotion = () =>
    Boolean(window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches);

  const get = id => document.getElementById("usage-" + id);

  const node = (tag, text, className) => {
    const el = document.createElement(tag);
    if (text !== undefined && text !== null) el.textContent = String(text);
    if (className) el.className = className;
    return el;
  };

  const svgEl = (tag, attrs, text) => {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    if (attrs) {
      Object.entries(attrs).forEach(([k, v]) => el.setAttribute(k, String(v)));
    }
    if (text !== undefined && text !== null) el.textContent = String(text);
    return el;
  };

  const readJson = id => {
    const el = get(id);
    if (!el || !el.textContent) return null;
    try {
      return JSON.parse(el.textContent);
    } catch {
      return null;
    }
  };

  // Hamilton (largest-remainder) integer percentages summing cleanly to 100.
  function hamiltonPct(counts) {
    const sum = counts.reduce((acc, c) => acc + c, 0);
    if (!sum) return counts.map(() => 0);
    const exact = counts.map(c => (100 * c) / sum);
    const floored = exact.map(v => Math.floor(v));
    let rem = 100 - floored.reduce((acc, v) => acc + v, 0);
    const order = counts.map((_, i) => i).sort((a, b) => {
      const diff = (exact[b] - floored[b]) - (exact[a] - floored[a]);
      if (diff !== 0) return diff;
      if (counts[b] !== counts[a]) return counts[b] - counts[a];
      return a - b;
    });
    for (let k = 0; k < order.length && rem > 0; k++) {
      floored[order[k]] += 1;
      rem -= 1;
    }
    return floored;
  }

  function scaleRound(max) {
    let unit = 1;
    for (;;) {
      const steps = [unit, 2 * unit, 5 * unit];
      for (let i = 0; i < steps.length; i++) {
        const step = steps[i];
        if (step * 4 >= max) {
          const top = Math.ceil(Math.max(1, max) / step) * step;
          return [top, step];
        }
      }
      unit *= 10;
    }
  }

  // Paper has no disclosure to open: the folded days print with the rest.
  const dayFolds = () =>
    Array.from(document.querySelectorAll(".usage-days"), table => table.closest("details")).filter(Boolean);
  let unfoldedForPrint = [];
  addEventListener("beforeprint", () => {
    unfoldedForPrint = dayFolds().filter(fold => !fold.open);
    unfoldedForPrint.forEach(fold => { fold.open = true; });
  });
  addEventListener("afterprint", () => {
    unfoldedForPrint.forEach(fold => { fold.open = false; });
  });

  // Jump from a pinned Chronicle day (or observance) to its Day-by-Day ledger row.
  function jumpToDayRow(iso) {
    const tr = document.getElementById("day-" + iso);
    if (!tr) return;
    const fold = tr.closest("details.usage-days-fold");
    if (fold && !fold.open) fold.open = true;
    tr.scrollIntoView({ behavior: reducedMotion() ? "auto" : "smooth", block: "center" });
    tr.classList.remove("is-flash");
    void tr.offsetWidth;
    tr.classList.add("is-flash");
    setTimeout(() => tr.classList.remove("is-flash"), 1400);
  }

  // ==== 1. CHRONICLE INTERACTIVE READOUT & PINNING ==========================
  (function initChronicle() {
    const bars = readJson("chronicle-data");
    const svg = get("chronicle-svg");
    const readout = get("chronicle-readout");
    const pinActions = get("chronicle-pin-actions");
    const live = get("chronicle-live");
    const cursor = get("chron-cursor");
    if (!Array.isArray(bars) || !bars.length || !svg || !readout) return;

    const barEls = Array.from(svg.querySelectorAll(".usage-bar"));
    let defaultIdx = bars.length - 1;
    for (let i = bars.length - 1; i >= 0; i--) {
      if (!bars[i].today && !bars[i].excluded) {
        defaultIdx = i;
        break;
      }
    }
    let pinnedIdx = null;

    function buildReadoutText(b) {
      const span = node("span");
      span.append(node("strong", b.weekday + " " + b.label));
      if (b.feast) {
        span.append(document.createTextNode(" · "), node("em", b.feast));
      }
      span.append(
        document.createTextNode(" — "),
        node("strong", b.users),
        document.createTextNode(b.users === 1 ? " reader" : " readers")
      );
      if (b.ret !== undefined && b.newR !== undefined) {
        span.append(document.createTextNode(" (" + b.ret + " returning, " + b.newR + " new)"));
      }
      if (b.avg !== undefined) {
        span.append(document.createTextNode(" · 7d avg " + b.avg));
      }
      if (b.today) {
        span.append(document.createTextNode(" · in progress"));
      } else if (b.excluded) {
        span.append(document.createTextNode(" · excluded from averages"));
      }
      return span;
    }

    function showBar(idx, isPinned, announce) {
      const clamped = Math.max(0, Math.min(bars.length - 1, idx));
      const b = bars[clamped];
      if (cursor) {
        cursor.setAttribute("x1", b.cx);
        cursor.setAttribute("x2", b.cx);
        cursor.classList.toggle("is-pinned", Boolean(isPinned));
      }
      barEls.forEach((el, i) => el.classList.toggle("is-active", i === clamped));

      readout.replaceChildren();
      const dot = node("span", "", "usage-feast-dot" + (b.color ? " day-color-" + b.color : ""));
      dot.setAttribute("aria-hidden", "true");
      readout.append(dot);
      const textSpan = buildReadoutText(b);
      readout.append(textSpan);

      if (pinActions) {
        pinActions.replaceChildren();
        if (isPinned) {
          const h = b.hours || [0, 0, 0, 0, 0, 0, 0];
          const hourSummary =
            "L " + h[0] + " · P " + h[1] + " · T " + h[2] + " · S " + h[3] +
            " · N " + h[4] + " · V " + h[5] + " · C " + h[6];
          pinActions.append(node("span", hourSummary, "usage-pin-hours"));
          const jumpBtn = node("button", "Table ↓", "usage-quiet-link");
          jumpBtn.type = "button";
          jumpBtn.addEventListener("click", () => jumpToDayRow(b.day));
          const unpinBtn = node("button", "Unpin", "usage-quiet-link");
          unpinBtn.type = "button";
          unpinBtn.addEventListener("click", () => {
            pinnedIdx = null;
            showBar(defaultIdx, false, true);
          });
          pinActions.append(jumpBtn, unpinBtn);
          pinActions.hidden = false;
        } else {
          pinActions.hidden = true;
        }
      }

      if (announce && live) {
        live.textContent = (isPinned ? "Pinned: " : "") + textSpan.textContent;
      }
    }

    function indexFromClientX(clientX) {
      const rect = svg.getBoundingClientRect();
      if (!rect.width) return defaultIdx;
      const frac = Math.max(0, Math.min(0.9999, (clientX - rect.left) / rect.width));
      return Math.floor(frac * bars.length);
    }

    svg.addEventListener("pointermove", ev => {
      if (ev.pointerType !== "mouse" || pinnedIdx !== null) return;
      showBar(indexFromClientX(ev.clientX), false, false);
    });

    svg.addEventListener("pointerleave", () => {
      if (pinnedIdx === null) showBar(defaultIdx, false, false);
    });

    svg.addEventListener("click", ev => {
      const idx = indexFromClientX(ev.clientX);
      pinnedIdx = pinnedIdx === idx ? null : idx;
      showBar(pinnedIdx !== null ? pinnedIdx : defaultIdx, pinnedIdx !== null, true);
    });

    svg.addEventListener("keydown", ev => {
      const base = pinnedIdx !== null ? pinnedIdx : defaultIdx;
      let next = null;
      if (ev.key === "ArrowLeft") next = Math.max(0, base - 1);
      else if (ev.key === "ArrowRight") next = Math.min(bars.length - 1, base + 1);
      else if (ev.key === "Home") next = 0;
      else if (ev.key === "End") next = bars.length - 1;
      else if (ev.key === "Escape" && pinnedIdx !== null) {
        ev.preventDefault();
        pinnedIdx = null;
        showBar(defaultIdx, false, true);
        return;
      }
      if (next !== null) {
        ev.preventDefault();
        pinnedIdx = next;
        showBar(pinnedIdx, true, true);
      }
    });

    // Clickable Notable Observances pin that day on the Chronicle chart.
    document.querySelectorAll(".usage-observance-link").forEach(link => {
      link.addEventListener("click", ev => {
        const raw = link.getAttribute("data-bar-idx");
        if (raw === null) return;
        const idx = Number(raw);
        if (!Number.isFinite(idx) || idx < 0 || idx >= bars.length) return;
        ev.preventDefault();
        pinnedIdx = idx;
        showBar(idx, true, true);
        const bar = get("chronicle-readout-bar");
        if (bar) bar.scrollIntoView({ behavior: reducedMotion() ? "auto" : "smooth", block: "nearest" });
      });
    });

    showBar(defaultIdx, false, false);
  })();

  // ==== 2. HOROLOGIUM OF PRACTICE (ARC DRAG, ORB GLIDE, 3-LENS SWITCH) =====
  let activeHorologiumSlug = "lauds";
  (function initHorologium() {
    const data = readJson("horologium-data");
    const root = get("horologium");
    const stage = get("horo-stage");
    if (!data || !Array.isArray(data.stops) || !data.stops.length || !root || !stage) return;

    const H_CX = 180;
    const H_CY = 158;
    const H_RX = 118;
    const H_RY = 104;
    const H_NRY = 24;
    const H_U0 = 7.2;
    const H_LMAX = 34;

    const stops = data.stops;
    const bySlug = {};
    stops.forEach(s => { bySlug[s.slug] = s; });

    activeHorologiumSlug = root.getAttribute("data-active") || stops[0].slug;
    let activeLens = root.getAttribute("data-lens") || "opened";
    let horoAngle = Number((bySlug[activeHorologiumSlug] || stops[0]).angle);
    let horoLastDeg = null;
    let horoAnim = null;

    const orbEl = document.getElementById("u-horo-orb");
    const washEl = document.getElementById("u-horo-wash");
    const litEl = document.getElementById("u-horo-lit");
    const sunEl = document.getElementById("u-orb-sun");
    const moonEl = document.getElementById("u-orb-moon");
    const starEl = document.getElementById("u-orb-star");
    const calEl = document.getElementById("u-horo-cal");
    const plumesEl = document.getElementById("u-horo-plumes");
    const initialsEl = document.getElementById("u-horo-initials");
    const readoutEl = get("horo-readout");
    const captionEl = get("horo-caption");
    const stopBtns = Array.from(document.querySelectorAll(".usage-horo-stop"));
    const hourRows = Array.from(document.querySelectorAll(".usage-hour-row"));
    const lensBtns = Array.from(document.querySelectorAll(".usage-horo-lens"));

    function horoPoint(deg, scale) {
      const s = scale === undefined ? 1 : scale;
      const rad = (deg * Math.PI) / 180;
      const sin = Math.sin(rad);
      const ry = sin >= 0 ? H_RY : H_NRY;
      return [H_CX + Math.cos(rad) * H_RX * s, H_CY - sin * ry * s];
    }

    function horoNormal(deg) {
      const rad = (deg * Math.PI) / 180;
      const gx = Math.cos(rad) / H_RX;
      const gy = -Math.sin(rad) / H_RY;
      const len = Math.hypot(gx, gy) || 1;
      return [gx / len, gy / len];
    }

    function placeOrb(deg) {
      const rising = horoLastDeg !== null && deg > horoLastDeg;
      horoLastDeg = deg;
      const pt = horoPoint(deg, 1);
      const x = pt[0];
      const y = pt[1];
      if (orbEl) orbEl.setAttribute("transform", "translate(" + x.toFixed(1) + ", " + y.toFixed(1) + ")");
      if (washEl) {
        washEl.setAttribute("cx", ((x / 360) * 100).toFixed(1) + "%");
        washEl.setAttribute("cy", (((y + 8) / 220) * 100).toFixed(1) + "%");
      }
      if (litEl) {
        const d = ((deg % 360) + 360) % 360;
        const dawn = horoPoint(168, 1);
        let ex = x;
        let ey = y;
        let k = 1;
        if ((d > 168 && d <= 270) || (d > 270 && rising)) {
          k = 0;
        } else if (d > 270) {
          ex = H_CX + H_RX;
          ey = H_CY;
          k = Math.max(0, 1 - (360 - d) / 40);
        }
        litEl.setAttribute(
          "d",
          "M " + dawn[0].toFixed(1) + " " + dawn[1].toFixed(1) +
            " A " + H_RX + " " + H_RY + " 0 0 1 " + ex.toFixed(1) + " " + ey.toFixed(1)
        );
        litEl.style.opacity = (0.78 * k).toFixed(2);
      }
    }

    function metricVal(s) {
      if (s.matins) return null;
      if (activeLens === "opened") return s.openStr === "—" ? null : s.openPct;
      if (s.lowN) return null;
      if (activeLens === "timely") return s.timelyPct !== undefined ? s.timelyPct : null;
      return s.prayedPct !== undefined ? s.prayedPct : null;
    }

    function drawPlumesAndReadout() {
      const ceil = activeLens === "opened" ? data.openCeil : 100;
      const calVal = activeLens === "opened" ? Math.round(data.openCeil / 2) : 50;
      const calR = H_U0 + (calVal / ceil) * H_LMAX;
      const rxC = H_RX + calR;
      const ryC = H_RY + calR;
      const cl = horoPoint(79, 1);
      const cn = horoNormal(79);

      if (calEl) {
        calEl.replaceChildren(
          svgEl("path", {
            class: "usage-horo-cal-arc",
            d: "M " + (H_CX - rxC).toFixed(1) + " " + H_CY +
              " A " + rxC.toFixed(1) + " " + ryC.toFixed(1) + " 0 0 1 " + (H_CX + rxC).toFixed(1) + " " + H_CY,
          }),
          svgEl("text", {
            class: "usage-horo-cal-label",
            x: (cl[0] + cn[0] * (calR + 6)).toFixed(1),
            y: (cl[1] + cn[1] * (calR + 6)).toFixed(1),
            "text-anchor": "middle",
          }, calVal + "%")
        );
      }

      if (plumesEl && initialsEl) {
        const plumeNodes = [];
        const initNodes = [];
        stops.forEach(s => {
          const isAct = s.slug === activeHorologiumSlug;
          if (s.matins) {
            initNodes.push(
              svgEl("text", {
                class: "usage-horo-matins-lbl" + (isAct ? " is-active" : ""),
                x: H_CX,
                y: H_CY + H_NRY + 22,
                "text-anchor": "middle",
              }, "MATINS · " + s.count)
            );
            return;
          }
          const angle = Number(s.angle);
          const pt = horoPoint(angle, 1);
          const norm = horoNormal(angle);
          const tx = -norm[1];
          const ty = norm[0];
          const val = metricVal(s);

          if (val !== null) {
            const len = (val / ceil) * H_LMAX;
            const w = Math.min(3.2, 1.35 + len * 0.06);
            const q = (u, v) =>
              (pt[0] + u * norm[0] + v * tx).toFixed(1) + "," + (pt[1] + u * norm[1] + v * ty).toFixed(1);
            const dLancet =
              "M " + q(H_U0, -0.7) +
              " Q " + q(H_U0 + 0.25 * len, -w) + " " + q(H_U0 + len, 0) +
              " Q " + q(H_U0 + 0.25 * len, w) + " " + q(H_U0, 0.7) + " Z";
            const g = svgEl("g", { class: "usage-horo-plume" + (isAct ? " is-active" : "") });
            g.append(svgEl("path", { class: "usage-plume-body", d: dLancet }));
            if (isAct) {
              g.append(
                svgEl("path", {
                  class: "usage-plume-axis",
                  d: "M " + (pt[0] + H_U0 * norm[0]).toFixed(1) + " " + (pt[1] + H_U0 * norm[1]).toFixed(1) +
                    " L " + (pt[0] + (H_U0 + len) * norm[0]).toFixed(1) + " " + (pt[1] + (H_U0 + len) * norm[1]).toFixed(1),
                }),
                svgEl("text", {
                  class: "usage-plume-tip",
                  x: Math.max(16, Math.min(344, pt[0] + (H_U0 + len + 8) * norm[0])).toFixed(1),
                  y: (pt[1] + (H_U0 + len + 8) * norm[1] + 2.5).toFixed(1),
                  "text-anchor": "middle",
                }, val + "%")
              );
            }
            plumeNodes.push(g);
          }

          if (!isAct) {
            const ip = horoPoint(angle, 0.87);
            initNodes.push(
              svgEl("text", {
                class: "usage-horo-init",
                x: ip[0].toFixed(1),
                y: (ip[1] + 2.6).toFixed(1),
                "text-anchor": "middle",
              }, s.init)
            );
          }
        });
        plumesEl.replaceChildren(...plumeNodes);
        initialsEl.replaceChildren(...initNodes);
      }

      const act = bySlug[activeHorologiumSlug] || stops[0];
      if (readoutEl) {
        let fig;
        let unit;
        let sub;
        if (act.matins) {
          fig = String(act.count);
          unit = act.count === 1 ? "open" : "opens";
          sub = "Unlisted web preview";
        } else if (activeLens === "opened") {
          fig = act.openStr;
          unit = "of visits";
          sub = data.hasKeeping
            ? act.avgDay + "/day · " + act.timelyStr + " timely · " + act.prayedStr + " prayed"
            : act.avgDay + "/day · " + act.count + " opens";
        } else if (activeLens === "timely") {
          fig = act.timelyStr;
          unit = "at its time";
          sub = act.openStr + " open (" + act.avgDay + "/d) · " + act.prayedStr + " prayed";
        } else {
          fig = act.prayedStr;
          unit = "prayed to end";
          sub = act.openStr + " open (" + act.avgDay + "/d) · " + act.timelyStr + " timely";
        }
        const figNode = node("span", fig + " ", "usage-horo-figure");
        figNode.append(node("em", unit));
        readoutEl.replaceChildren(
          node("span", act.name + " · " + act.clock, "usage-horo-kicker"),
          figNode,
          node("span", sub, "usage-horo-sub")
        );
      }

      if (captionEl) {
        if (activeLens === "opened") {
          captionEl.textContent =
            "Plume length shows share of daily visits opening each hour (0–" +
            data.openCeil + "% scale; dashed ring = " + Math.round(data.openCeil / 2) + "%).";
        } else if (activeLens === "timely") {
          captionEl.textContent =
            "Plume length shows share opened in its canonical clock window (0–100% scale; dashed ring = 50%).";
        } else {
          captionEl.textContent =
            "Plume length shows share read unhurriedly to the end (0–100% scale; dashed ring = 50%).";
        }
      }
    }

    function selectHour(slug, animate) {
      const s = bySlug[slug];
      if (!s) return;
      activeHorologiumSlug = slug;
      root.setAttribute("data-active", slug);

      if (sunEl) sunEl.setAttribute("opacity", s.sign === "sun" ? "1" : "0");
      if (moonEl) moonEl.setAttribute("opacity", s.sign === "moon" ? "1" : "0");
      if (starEl) starEl.setAttribute("opacity", s.sign === "star" ? "1" : "0");

      stopBtns.forEach(btn => {
        const on = btn.getAttribute("data-hour") === slug;
        btn.classList.toggle("is-active", on);
        btn.setAttribute("aria-pressed", String(on));
      });
      hourRows.forEach(row => {
        const on = row.getAttribute("data-hour") === slug;
        row.classList.toggle("is-active", on);
        row.setAttribute("aria-pressed", String(on));
      });

      drawPlumesAndReadout();

      const rawTarget = Number(s.angle);
      let target = rawTarget;
      if (rawTarget > 180) target = horoAngle <= 90 ? rawTarget - 360 : rawTarget;
      else if (horoAngle < 0 && target > 90) horoAngle += 360;
      else if (horoAngle > 180 && target <= 90) horoAngle -= 360;

      if (horoAnim) {
        cancelAnimationFrame(horoAnim);
        horoAnim = null;
      }
      if (!animate || reducedMotion() || Math.abs(target - horoAngle) < 0.2) {
        horoAngle = target;
        placeOrb(horoAngle);
        return;
      }
      const start = horoAngle;
      const t0 = performance.now();
      const dur = Math.abs(target - start) > 100 ? 540 : 360;
      function step(now) {
        const t = Math.min(1, (now - t0) / dur);
        const ease = 1 - Math.pow(1 - t, 3);
        horoAngle = start + (target - start) * ease;
        placeOrb(horoAngle);
        if (t < 1) {
          horoAnim = requestAnimationFrame(step);
        } else {
          horoAnim = null;
        }
      }
      horoAnim = requestAnimationFrame(step);
    }

    stopBtns.forEach((btn, idx) => {
      const slug = btn.getAttribute("data-hour");
      btn.addEventListener("mouseenter", () => selectHour(slug, true));
      btn.addEventListener("click", () => selectHour(slug, true));
      btn.addEventListener("keydown", ev => {
        let next = null;
        if (ev.key === "ArrowRight") next = (idx + 1) % stopBtns.length;
        else if (ev.key === "ArrowLeft") next = (idx - 1 + stopBtns.length) % stopBtns.length;
        else if (ev.key === "Home") next = 0;
        else if (ev.key === "End") next = stopBtns.length - 1;
        if (next !== null) {
          ev.preventDefault();
          const targetBtn = stopBtns[next];
          targetBtn.focus();
          selectHour(targetBtn.getAttribute("data-hour"), true);
        }
      });
    });

    hourRows.forEach(row => {
      const slug = row.getAttribute("data-hour");
      row.addEventListener("mouseenter", () => selectHour(slug, true));
      row.addEventListener("click", () => selectHour(slug, true));
      row.addEventListener("focus", () => selectHour(slug, true));
    });

    lensBtns.forEach(btn => {
      btn.addEventListener("click", () => {
        const lens = btn.getAttribute("data-lens");
        if (!lens || lens === activeLens) return;
        activeLens = lens;
        root.setAttribute("data-lens", activeLens);
        lensBtns.forEach(b => b.setAttribute("aria-pressed", String(b === btn)));
        drawPlumesAndReadout();
      });
    });

    // Smooth ew-resize pointer drag across the painted Horologium arc.
    let dragging = false;
    function pickFromPointer(ev) {
      const rect = stage.getBoundingClientRect();
      if (!rect.width || !rect.height) return;
      const x = ((ev.clientX - rect.left) / rect.width) * 360;
      const y = ((ev.clientY - rect.top) / rect.height) * 220 - 8;
      if (y > H_CY + 10 && Math.abs(x - H_CX) < 55) {
        if (activeHorologiumSlug !== "matins") selectHour("matins", true);
        return;
      }
      let best = stops[0].slug;
      let bestDist = Infinity;
      stops.forEach(s => {
        if (s.matins) return;
        const p = horoPoint(Number(s.angle), 1);
        const dist = Math.hypot(x - p[0], y - p[1]);
        if (dist < bestDist) {
          bestDist = dist;
          best = s.slug;
        }
      });
      if (best !== activeHorologiumSlug) selectHour(best, true);
    }

    stage.addEventListener("pointerdown", ev => {
      if (ev.pointerType === "mouse" && ev.button !== 0) return;
      if (ev.target && ev.target.closest("button")) return;
      dragging = true;
      if (stage.setPointerCapture) stage.setPointerCapture(ev.pointerId);
      pickFromPointer(ev);
    });
    stage.addEventListener("pointermove", ev => {
      if (dragging) pickFromPointer(ev);
    });
    const endDrag = ev => {
      if (!dragging) return;
      dragging = false;
      if (ev && stage.hasPointerCapture && stage.hasPointerCapture(ev.pointerId)) {
        stage.releasePointerCapture(ev.pointerId);
      }
    };
    stage.addEventListener("pointerup", endDrag);
    stage.addEventListener("pointercancel", endDrag);
    stage.addEventListener("lostpointercapture", endDrag);

    selectHour(activeHorologiumSlug, false);
  })();

  // ==== 3. DAY-BY-DAY INLINE ROW DETAIL TOGGLE ==============================
  (function initDayTableDetails() {
    const tables = Array.from(document.querySelectorAll(".usage-days"));
    if (!tables.length) return;

    const colSpanForViewport = () =>
      window.matchMedia && window.matchMedia("(max-width: 940px)").matches ? 10 : 13;

    tables.forEach(table => {
      const tbody = table.querySelector("tbody");
      if (!tbody) return;
      tbody.addEventListener("click", ev => {
        const btn = ev.target && ev.target.closest(".usage-day-toggle");
        if (!btn) return;
        const tr = btn.closest("tr");
        if (!tr) return;

        const next = tr.nextElementSibling;
        if (next && next.classList.contains("usage-day-detail")) {
          next.remove();
          btn.setAttribute("aria-expanded", "false");
          return;
        }

        tbody.querySelectorAll("tr.usage-day-detail").forEach(row => {
          const prev = row.previousElementSibling;
          if (prev) {
            const prevBtn = prev.querySelector(".usage-day-toggle");
            if (prevBtn) prevBtn.setAttribute("aria-expanded", "false");
          }
          row.remove();
        });

        const feast = tr.getAttribute("data-feast") || "Feria";
        const color = tr.getAttribute("data-color") || "";
        const rank = tr.getAttribute("data-rank") || "";
        const ordo = tr.getAttribute("data-ordo") || "0";
        const matins = tr.getAttribute("data-matins") || "0";
        const reminders = tr.getAttribute("data-reminders") || "0";
        const exclNote = tr.getAttribute("data-note") || "";

        const detail = node("tr", "", "usage-day-detail");
        const td = node("td");
        td.colSpan = colSpanForViewport();
        td.append(node("strong", feast));
        if (color) {
          td.append(document.createTextNode(" (" + color + (rank ? ", " + rank : "") + ")"));
        }
        td.append(
          document.createTextNode(
            " · Ordo " + ordo + " · Matins " + matins + " · Web reminders " + reminders
          )
        );
        if (tr.classList.contains("usage-excluded") && exclNote) {
          td.append(document.createTextNode(" · Excluded: " + exclNote));
        }
        detail.append(td);
        tr.after(detail);
        btn.setAttribute("aria-expanded", "true");
      });
    });

    addEventListener("resize", () => {
      const span = colSpanForViewport();
      document.querySelectorAll(".usage-day-detail > td").forEach(td => {
        td.colSpan = span;
      });
    });
  })();

  // ==== 4. EXPLORE TRENDS OVER TIME (MULTI-SERIES, BEADS, ASTROLABE) ========
  (function initExplorer() {
    const root = document.querySelector(".usage-explorer");
    if (!root) return;
    const groups = readJson("trend-data");
    if (!Array.isArray(groups) || !groups.length || !groups[0].Points || !groups[0].Points.length) return;

    const compare = get("compare");
    const interval = get("interval");
    const measure = get("measure");
    const slider = get("explore-date");
    const prevBtn = get("explore-prev");
    const nextBtn = get("explore-next");
    const chart = get("explore-chart");
    const beadsEl = get("explore-beads");
    if (!compare || !interval || !measure || !slider || !chart) return;

    const selected = control =>
      control === compare ? control.value : control.querySelector("input:checked").value;

    const params = new URLSearchParams(location.search);
    [
      [compare, "compare"],
      [interval, "interval"],
      [measure, "measure"],
    ].forEach(([control, key]) => {
      const val = params.get(key);
      if (!val) return;
      if (control === compare) {
        if (Array.from(control.options).some(opt => opt.value === val)) control.value = val;
      } else {
        const option = Array.from(control.querySelectorAll("input")).find(inp => inp.value === val);
        if (option) option.checked = true;
      }
    });

    // Two or three weeks make no line: a short window opens by day.
    if (!params.has("interval") && groups[0].Points.length < 21) {
      const dayRadio = interval.querySelector("input[value=day]");
      if (dayRadio) dayRadio.checked = true;
    }

    const parseDate = day => new Date(day + "T12:00:00Z");
    const formatDate = day =>
      parseDate(day).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });
    const sumCounts = counts => counts.reduce((acc, c) => acc + c, 0);
    const rangeLabel = bucket =>
      bucket.first === bucket.last ? formatDate(bucket.first) : formatDate(bucket.first) + " – " + formatDate(bucket.last);

    let group = groups[0];
    let buckets = [];
    let current = 0;
    let hiddenSeries = new Set();
    let seriesMatrix = [];
    let chartCeiling = 100;
    let hasVisibleData = false;

    const xOf = index => (buckets.length <= 1 ? 360 : 8 + (704 * index) / (buckets.length - 1));
    const yOf = val => 210 - (200 * val) / chartCeiling;

    function toneClass(s) {
      if (group.Tones && group.Tones[s]) return "usage-tone-" + group.Tones[s];
      return "usage-series-" + (s % 4);
    }

    function dashClass(s) {
      return "usage-dash-" + (s % 4);
    }

    // Calendar weeks (Mon–Sun), omitting excluded crawl/test days from buckets.
    function aggregate(points) {
      const result = [];
      const weekly = selected(interval) === "week";
      for (let idx = 0; idx < points.length; idx++) {
        const pt = points[idx];
        const dt = parseDate(pt.Day);
        dt.setUTCDate(dt.getUTCDate() - ((dt.getUTCDay() + 6) % 7));
        const key = weekly ? dt.toISOString().slice(0, 10) : pt.Day;
        let bucket = result[result.length - 1];
        if (!bucket || bucket.key !== key) {
          bucket = {
            key: key,
            first: pt.Day,
            last: pt.Day,
            counts: pt.Counts.map(() => 0),
            users: 0,
            days: 0,
            reported: 0,
          };
          result.push(bucket);
        }
        bucket.last = pt.Day;
        bucket.days += 1;
        bucket.users += pt.Users || 0;
        if (sumCounts(pt.Counts) > 0) bucket.reported += 1;
        for (let s = 0; s < pt.Counts.length; s++) {
          bucket.counts[s] += pt.Counts[s];
        }
      }
      return result;
    }

    function formatShare(count, denom, hamPct) {
      if (!denom) return "—";
      if (denom < 20) return count + " of " + denom;
      return (hamPct !== null ? hamPct : Math.round((100 * count) / denom)) + "%";
    }

    function valueNodes(count, denom, hamPct, compact) {
      const countText = compact ? String(count) : count + (count === 1 ? " reader" : " readers");
      const shareText = formatShare(count, denom, hamPct);
      const pair = selected(measure) === "share" ? [shareText, countText] : [countText, shareText];
      return [
        node("span", pair[0], "usage-value-primary"),
        node("span", " (" + pair[1] + ")", "usage-value-secondary"),
      ];
    }

    function inspect(index) {
      if (!buckets.length) return;
      current = Math.max(0, Math.min(index, buckets.length - 1));
      const bucket = buckets[current];
      const shares = selected(measure) === "share";
      const denom = group.Overlap ? bucket.users : sumCounts(bucket.counts);
      const hamShares = !group.Overlap && denom >= 20 ? hamiltonPct(bucket.counts) : null;

      slider.value = String(current);
      slider.setAttribute("aria-valuetext", rangeLabel(bucket));
      const fillPct = buckets.length > 1 ? (current / (buckets.length - 1)) * 100 : 100;
      slider.style.setProperty("--fill-pct", fillPct.toFixed(1) + "%");
      if (prevBtn) prevBtn.disabled = current <= 0;
      if (nextBtn) nextBtn.disabled = current >= buckets.length - 1;

      const cx = xOf(current);
      const cursor = get("explore-cursor");
      if (cursor) {
        cursor.style.display = hasVisibleData ? "" : "none";
        cursor.setAttribute("x1", cx.toFixed(2));
        cursor.setAttribute("x2", cx.toFixed(2));
      }

      // HTML overlay beads stay true circles even though SVG uses preserveAspectRatio="none".
      if (beadsEl) {
        if (!hasVisibleData) {
          beadsEl.replaceChildren();
        } else {
          const beads = [];
          group.Series.forEach((_, s) => {
            if (hiddenSeries.has(s)) return;
            const v = seriesMatrix[current] ? seriesMatrix[current][s] : null;
            if (v === null) return;
            const bead = node("span", "", "usage-explore-bead " + toneClass(s));
            bead.style.left = ((cx / 720) * 100).toFixed(2) + "%";
            bead.style.top = ((yOf(v) / 220) * 100).toFixed(2) + "%";
            beads.push(bead);
          });
          beadsEl.replaceChildren(...beads);
        }
      }

      const allPts = group.Points;
      const today = allPts[allPts.length - 1].Day;
      get("inspect-date").textContent =
        rangeLabel(bucket) + (bucket.last === today ? " · In progress" : "");

      const values = get("inspect-values");
      values.replaceChildren();
      group.Series.forEach((label, s) => {
        if (hiddenSeries.has(s)) return;
        const started = !group.Starts || !group.Starts[s] || bucket.last >= group.Starts[s];
        const item = node("div");
        const dt = node("dt");
        const swatch = node("i", "", "usage-inspect-dot " + toneClass(s));
        swatch.setAttribute("aria-hidden", "true");
        dt.append(swatch, document.createTextNode(label));
        const dd = node("dd");
        if (!started) {
          dd.append(node("span", "—", "usage-value-secondary"));
        } else {
          dd.append(...valueNodes(bucket.counts[s], denom, hamShares ? hamShares[s] : null, false));
        }
        item.append(dt, dd);
        values.append(item);
      });

      const weekly = selected(interval) === "week";
      const partial = weekly && bucket.days < 7 ? " Partial week in this view." : "";
      const overlapHint = group.Overlap && shares ? " Share of daily readers." : "";
      const obsNote = denom
        ? (weekly ? bucket.reported + " of " + bucket.days + (bucket.days === 1 ? " day" : " days") + " reported." : "")
        : "No observations. Percentages are unavailable.";
      const note = get("inspect-note");
      note.textContent = (obsNote + overlapHint + partial).trim();
      note.hidden = !note.textContent;
    }

    function renderTable() {
      const tbl = get("explore-table");
      tbl.replaceChildren();
      const shares = selected(measure) === "share";
      tbl.append(
        node(
          "caption",
          group.Label + ": " +
            (shares ? "percentages, with readers in parentheses" : "readers, with percentages in parentheses") +
            "; newest first"
        )
      );
      const thead = node("thead");
      const hRow = node("tr");
      ["Period"].concat(group.Series, ["Days observed"]).forEach(label => {
        const th = node("th", label);
        th.scope = "col";
        hRow.append(th);
      });
      thead.append(hRow);
      tbl.append(thead);

      const tbody = node("tbody");
      buckets.slice().reverse().forEach(bucket => {
        const tr = node("tr");
        const th = node("th", rangeLabel(bucket));
        th.scope = "row";
        tr.append(th);
        const denom = group.Overlap ? bucket.users : sumCounts(bucket.counts);
        const hamShares = !group.Overlap && denom >= 20 ? hamiltonPct(bucket.counts) : null;
        bucket.counts.forEach((count, s) => {
          const td = node("td");
          const started = !group.Starts || !group.Starts[s] || bucket.last >= group.Starts[s];
          if (!started) {
            td.append(node("span", "—", "usage-value-secondary"));
          } else {
            td.append(...valueNodes(count, denom, hamShares ? hamShares[s] : null, true));
          }
          tr.append(td);
        });
        tr.append(node("td", bucket.reported + " / " + bucket.days));
        tbody.append(tr);
      });
      tbl.append(tbody);
    }

    function links() {
      // Preserve the exploration when the server supplies a different window.
      const values = {
        compare: compare.value,
        interval: selected(interval),
        measure: selected(measure),
      };
      document.querySelectorAll(".usage-window a").forEach(link => {
        const target = new URL(link.href);
        target.searchParams.delete("start");
        Object.entries(values).forEach(([k, v]) => target.searchParams.set(k, v));
        link.href = target.pathname + target.search;
      });
    }

    function remember() {
      const url = new URL(location.href);
      url.searchParams.set("compare", compare.value);
      url.searchParams.set("interval", selected(interval));
      url.searchParams.set("measure", selected(measure));
      url.searchParams.delete("start");
      history.replaceState(null, "", url);
      links();
    }

    function draw() {
      const previous = buckets[current];
      group = groups.find(item => item.Key === compare.value) || groups[0];
      const rawPoints = group.Points.filter(p => !p.Excluded);
      let points = rawPoints.length ? rawPoints : group.Points;
      const firstNz = points.findIndex(pt => sumCounts(pt.Counts) > 0);
      if (firstNz >= 0) points = points.slice(firstNz);
      buckets = aggregate(points);

      const shares = selected(measure) === "share";
      const weekly = selected(interval) === "week";
      const allPts = group.Points;
      const today = allPts[allPts.length - 1].Day;

      // Compute plotted values per bucket & series, respecting Starts and Overlap.
      seriesMatrix = buckets.map(bucket => {
        const denom = group.Overlap ? bucket.users : sumCounts(bucket.counts);
        return bucket.counts.map((count, s) => {
          if (group.Starts && group.Starts[s] && bucket.last < group.Starts[s]) return null;
          if (!denom) return null;
          return shares ? (100 * count) / denom : count;
        });
      });

      const visibleValues = [];
      seriesMatrix.forEach(row => {
        row.forEach((v, s) => {
          if (v !== null && !hiddenSeries.has(s)) visibleValues.push(v);
        });
      });
      const rawPeak = visibleValues.length ? Math.max.apply(null, visibleValues) : 0;
      hasVisibleData = rawPeak > 0;
      const scaled = shares
        ? (rawPeak > 100 ? scaleRound(Math.ceil(rawPeak)) : [100, 50])
        : scaleRound(Math.ceil(Math.max(1, rawPeak)));
      chartCeiling = scaled[0];

      const apartAt = i =>
        i >= 0 && i < buckets.length && !shares && (buckets[i].last === today || (weekly && buckets[i].days < 7));

      const lines = get("explore-lines");
      const dotsEl = get("explore-dots");
      lines.replaceChildren();
      const staticDots = [];
      if (hasVisibleData) {
        group.Series.forEach((_, s) => {
          if (hiddenSeries.has(s)) return;
          let path = "";
          let connected = false;
          const cls = "usage-series-line " + toneClass(s) + " " + dashClass(s);
          buckets.forEach((bucket, idx) => {
            const v = seriesMatrix[idx][s];
            if (v === null) {
              connected = false;
              return;
            }
            const px = xOf(idx);
            const py = yOf(v);
            const apart = apartAt(idx);
            path += (connected && !apart ? "L" : "M") + px.toFixed(2) + "," + py.toFixed(2) + " ";
            connected = !apart;
            const prevDisconnected = idx === 0 || seriesMatrix[idx - 1][s] === null || apartAt(idx - 1);
            const nextDisconnected = idx === buckets.length - 1 || seriesMatrix[idx + 1][s] === null || apartAt(idx + 1);
            if (apart || (prevDisconnected && nextDisconnected)) {
              const dot = node("span", "", "usage-explore-dot " + toneClass(s));
              dot.style.left = ((px / 720) * 100).toFixed(2) + "%";
              dot.style.top = ((py / 220) * 100).toFixed(2) + "%";
              staticDots.push(dot);
            }
          });
          if (path) {
            lines.append(svgEl("path", { d: path, class: cls }));
          }
        });
      }
      if (dotsEl) dotsEl.replaceChildren(...staticDots);

      get("explore-max").textContent = shares ? chartCeiling + "%" : String(chartCeiling);
      const midEl = get("explore-mid");
      if (midEl) midEl.textContent = shares ? Math.round(chartCeiling / 2) + "%" : String(Math.round(chartCeiling / 2));

      // Borderless diamond multi-series toggle swatches (with Show all reset).
      const legend = get("explore-legend");
      legend.replaceChildren();
      group.Series.forEach((label, s) => {
        const on = !hiddenSeries.has(s);
        const btn = node("button", "", "usage-series-btn");
        btn.type = "button";
        btn.setAttribute("aria-pressed", String(on));
        const icon = svgEl("svg", { viewBox: "0 0 24 10", "aria-hidden": "true", focusable: "false" });
        icon.append(
          svgEl("path", { d: "M0 5H24", class: "usage-series-line " + toneClass(s) + " " + dashClass(s) }),
          svgEl("polygon", {
            points: "12,2 15,5 12,8 9,5",
            class: "usage-series-diamond " + toneClass(s) + (on ? "" : " is-off"),
          })
        );
        btn.append(icon, node("span", label));
        btn.addEventListener("click", () => {
          if (hiddenSeries.has(s)) {
            hiddenSeries.delete(s);
          } else if (hiddenSeries.size < group.Series.length - 1) {
            hiddenSeries.add(s);
          }
          draw();
        });
        legend.append(btn);
      });
      if (hiddenSeries.size > 0) {
        const resetBtn = node("button", "Show all", "usage-quiet-link usage-series-reset");
        resetBtn.type = "button";
        resetBtn.addEventListener("click", () => {
          hiddenSeries.clear();
          draw();
        });
        legend.append(resetBtn);
      }

      const reported = rawPoints.filter(pt => sumCounts(pt.Counts) > 0).length;
      get("explore-coverage").textContent =
        reported + " of " + rawPoints.length + (rawPoints.length === 1 ? " day" : " days") + " reported" +
        (firstNz > 0 ? " · Chart begins " + formatDate(points[0].Day) : "");
      get("explore-first").textContent = formatDate(points[0].Day);
      get("explore-last").textContent = formatDate(points[points.length - 1].Day);
      get("explore-chart-title").textContent =
        group.Label + ": " + (shares ? "share of category" : "readers") + " by " + selected(interval);
      get("explore-empty").hidden = hasVisibleData;

      slider.max = String(Math.max(0, buckets.length - 1));
      slider.disabled = buckets.length <= 1;
      const matched = previous
        ? buckets.findIndex(b => previous.last >= b.first && previous.last <= b.last)
        : -1;
      renderTable();
      inspect(matched >= 0 ? matched : buckets.length - 1);
    }

    compare.addEventListener("change", () => {
      hiddenSeries.clear();
      draw();
      remember();
    });
    [interval, measure].forEach(ctrl =>
      ctrl.addEventListener("change", () => {
        draw();
        remember();
      })
    );

    slider.addEventListener("input", () => inspect(Number(slider.value)));
    if (prevBtn) prevBtn.addEventListener("click", () => inspect(current - 1));
    if (nextBtn) nextBtn.addEventListener("click", () => inspect(current + 1));

    function pickFromChart(ev) {
      const bounds = chart.getBoundingClientRect();
      if (!bounds.width || buckets.length <= 1) return;
      const position = ((ev.clientX - bounds.left) / bounds.width) * 720;
      inspect(Math.round(((position - 8) / 704) * (buckets.length - 1)));
    }
    chart.addEventListener("pointerdown", pickFromChart);
    chart.addEventListener("pointermove", ev => {
      if (ev.pointerType === "mouse" || ev.buttons) pickFromChart(ev);
    });

    // Bridge from Horologium ("Compare hours over time ↓") into the Explorer drawer.
    const bridgeBtn = get("hours-to-trends");
    if (bridgeBtn) {
      bridgeBtn.addEventListener("click", () => {
        const targetKey =
          ["terce", "sext", "none", "matins"].indexOf(activeHorologiumSlug) >= 0
            ? "little-hours"
            : "major-hours";
        if (Array.from(compare.options).some(opt => opt.value === targetKey)) {
          compare.value = targetKey;
          hiddenSeries.clear();
          draw();
          remember();
        }
        const drawer = root.closest("details");
        if (drawer) {
          drawer.open = true;
          drawer.scrollIntoView({ behavior: reducedMotion() ? "auto" : "smooth", block: "start" });
        }
      });
    }

    draw();
    const fallback = document.querySelector(".usage-breakdown-fallback");
    if (fallback) fallback.hidden = true;
    root.hidden = false;

    // A bookmarked exploration opens where it was left, and keeps its controls from one period to
    // the next; otherwise the periods' links are left alone until a control is changed.
    if (params.has("compare")) {
      const drawer = root.closest("details");
      if (drawer) drawer.open = true;
      links();
    }
  })();
})();
