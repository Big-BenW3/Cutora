/* Cutora landing interactions.
   Vanilla canvas GradientASCII-style hero background.
   No framework, transform/opacity-only motion. */
(function () {
  "use strict";
  var reduce = window.matchMedia &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  /* ---------- theme (persisted) ---------- */
  var root = document.documentElement;
  function savedTheme() {
    try { return localStorage.getItem("cutora-theme") || "auto"; }
    catch (e) { return "auto"; }
  }
  function applyTheme(t) { root.setAttribute("data-theme", t); }
  window.toggleTheme = function () {
    var order = ["auto", "light", "dark"];
    var t = savedTheme();
    t = order[(order.indexOf(t) + 1) % order.length];
    try { localStorage.setItem("cutora-theme", t); } catch (e) {}
    applyTheme(t);
  };
  applyTheme(savedTheme());

  /* ---------- copy command ---------- */
  document.querySelectorAll("[data-copy]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var target = document.querySelector(btn.getAttribute("data-copy"));
      var text = target ? target.textContent.trim() : "";
      function done(ok) {
        var label = btn.querySelector("span");
        if (!label) return;
        var prev = label.textContent;
        label.textContent = ok ? "Copied" : "Copy failed";
        setTimeout(function () { label.textContent = prev; }, 1400);
      }
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(function () { done(true); }, function () { done(false); });
      } else {
        var ta = document.createElement("textarea");
        ta.value = text;
        document.body.appendChild(ta);
        ta.select();
        try { document.execCommand("copy"); done(true); }
        catch (e) { done(false); }
        document.body.removeChild(ta);
      }
    });
  });

  /* ---------- download split-button menu ---------- */
  var dlArrow = document.getElementById("dl-arrow");
  var dlMenu = document.getElementById("dl-menu");
  if (dlArrow && dlMenu) {
    dlMenu.hidden = false;
    dlMenu.style.display = "none";
    void dlMenu.offsetWidth; // settle initial state before first open
    function setDl(open) {
      dlArrow.setAttribute("aria-expanded", open ? "true" : "false");
      if (open) {
        dlMenu.style.display = "";
        requestAnimationFrame(function () {
          requestAnimationFrame(function () { dlMenu.classList.add("open"); });
        });
      } else {
        dlMenu.classList.remove("open");
        setTimeout(function () {
          if (dlArrow.getAttribute("aria-expanded") !== "true") dlMenu.style.display = "none";
        }, 180);
      }
    }
    dlArrow.addEventListener("click", function (e) {
      e.stopPropagation();
      setDl(dlArrow.getAttribute("aria-expanded") !== "true");
    });
    document.addEventListener("click", function (e) {
      if (!dlMenu.contains(e.target)) setDl(false);
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") { setDl(false); dlArrow.blur(); }
    });
    dlMenu.addEventListener("click", function (e) {
      if (e.target.closest("a")) setDl(false);
    });
  }
  var rvEls = document.querySelectorAll(".rv");
  if ("IntersectionObserver" in window && !reduce) {
    var rvObs = new IntersectionObserver(function (entries) {
      entries.forEach(function (en) {
        if (en.isIntersecting) {
          en.target.classList.add("in");
          rvObs.unobserve(en.target);
        }
      });
    }, { threshold: 0.12, rootMargin: "0px 0px -6% 0px" });
    rvEls.forEach(function (el) { rvObs.observe(el); });
  } else {
    rvEls.forEach(function (el) { el.classList.add("in"); });
  }

  /* ---------- how-it-works scrollytelling ----------
     Stable by design: the leader is the most-visible step, and a switch
     only happens when the leader is well inside view (or the current
     step has mostly left). No flicker while scrolling fast. */
  var steps = Array.prototype.slice.call(document.querySelectorAll(".step"));
  var shots = Array.prototype.slice.call(document.querySelectorAll(".shot"));
  function setStage(id) {
    steps.forEach(function (s) {
      s.classList.toggle("on", s.getAttribute("data-step") === id);
    });
    shots.forEach(function (sh) {
      sh.classList.toggle("on", sh.getAttribute("data-shot") === id);
    });
  }
  if (steps.length && "IntersectionObserver" in window) {
    var ratios = {};
    var current = null;
    var switchTimer = null;
    function pickLeader() {
      var best = null, bestR = 0;
      steps.forEach(function (s) {
        var id = s.getAttribute("data-step");
        var r = ratios[id] || 0;
        if (r > bestR) { bestR = r; best = id; }
      });
      return { id: best, ratio: bestR };
    }
    function settle() {
      var lead = pickLeader();
      if (!lead.id) return;
      var curR = current ? (ratios[current] || 0) : 0;
      if (lead.id !== current && (lead.ratio >= 0.55 || curR < 0.3)) {
        current = lead.id;
        if (switchTimer) clearTimeout(switchTimer);
        // Small dwell so the visual swap lands after the eye arrives.
        switchTimer = setTimeout(function () { setStage(current); }, 120);
      }
    }
    var stepObs = new IntersectionObserver(function (entries) {
      entries.forEach(function (en) {
        ratios[en.target.getAttribute("data-step")] = en.isIntersecting ? en.intersectionRatio : 0;
      });
      if (!reduce) {
        if (settle._t) return;
        settle._t = requestAnimationFrame(function () { settle._t = null; settle(); });
      } else {
        settle();
      }
    }, { threshold: [0.3, 0.5, 0.65, 0.8], rootMargin: "-12% 0px -12% 0px" });
    steps.forEach(function (s) { stepObs.observe(s); });
    current = "1";
    setStage("1");
  } else {
    steps.forEach(function (s, i) { if (i === 0) s.classList.add("on"); });
    shots.forEach(function (s, i) { if (i === 0) s.classList.add("on"); });
  }

  /* ---------- dev cards: typed terminal + agent chat ----------
     Decorative loops on the marketing page; both render their full
     content statically when reduced motion is on or JS never runs
     (HTML already contains the final state — JS only replays it). */
  (function devLoops() {
    var cliCode = document.getElementById("cli-type");
    var chat = document.getElementById("mcp-chat");
    if (!cliCode && !chat) return;

    var cliLines = cliCode
      ? cliCode.textContent.replace(/\s+$/, "").split("\n")
      : [];
    var bubbles = chat
      ? Array.prototype.slice.call(chat.querySelectorAll(".bubble"))
      : [];
    var visible = true;

    function paintCli(full) {
      if (!cliCode) return;
      cliCode.textContent = full ? cliLines.join("\n") : "";
    }

    function paintChat(all) {
      bubbles.forEach(function (b) { b.classList.toggle("on", !!all); });
    }

    if (reduce) {
      paintCli(true);
      paintChat(true);
      return;
    }

    var timers = [];
    function later(fn, ms) {
      timers.push(setTimeout(fn, ms));
    }
    function clearTimers() {
      timers.forEach(clearTimeout);
      timers = [];
    }

    function runCli(done) {
      if (!cliCode) { done(); return; }
      paintCli(false);
      var li = 0, ci = 0, out = "";
      function tick() {
        if (!visible) { later(tick, 400); return; }
        if (li >= cliLines.length) { later(done, 2600); return; }
        var line = cliLines[li];
        if (ci <= line.length) {
          out = cliLines.slice(0, li).join("\n") + (li ? "\n" : "") + line.slice(0, ci);
          cliCode.textContent = out;
          ci++;
          later(tick, line.charAt(ci - 1) === " " ? 18 : 30 + Math.random() * 34);
        } else {
          li++; ci = 0;
          later(tick, 550);
        }
      }
      tick();
    }

    function runChat(done) {
      if (!bubbles.length) { done(); return; }
      paintChat(false);
      var i = 0;
      function step() {
        if (!visible) { later(step, 400); return; }
        if (i >= bubbles.length) { later(done, 2400); return; }
        bubbles[i].classList.add("on");
        i++;
        later(step, 650);
      }
      later(step, 300);
    }

    function loop() {
      clearTimers();
      runCli(function () {
        runChat(function () {
          later(loop, 1200);
        });
      });
    }

    if ("IntersectionObserver" in window) {
      new IntersectionObserver(function (entries) {
        var vis = entries.some(function (e) { return e.isIntersecting; });
        if (vis && !visible) { visible = true; }
        else if (!vis) { visible = false; }
      }).observe(cliCode ? cliCode.closest(".devs") : chat.closest(".devs"));
    }
    loop();
  })();

  /* =========================================================
     Hero background: perspective grid floor receding to a
     magenta horizon — stars, glow band, travelling grid,
     film grain, pointer parallax, click rings. Canvas 2D only.
     ========================================================= */
  var bg = document.getElementById("hero-bg");
  if (bg) {
    var bctx = bg.getContext("2d");
    var BW = 0, BH = 0, DPR = 1;
    var mouse = { x: 0.5, y: 0.5, inside: false };
    var px = 0.5;                        // lerped horizontal parallax
    var bursts = [];
    var introT = reduce ? 1 : 0;
    var running = true;

    // Theme-aware: dark showcase by default, soft blush wash on light theme.
    var lightBg = false;
    function syncBgTheme() {
      var t = document.documentElement.getAttribute("data-theme");
      if (t === "light") lightBg = true;
      else if (t === "dark") lightBg = false;
      else if (window.matchMedia) lightBg = window.matchMedia("(prefers-color-scheme: light)").matches;
      else lightBg = false;
    }
    syncBgTheme();
    if (window.MutationObserver) {
      new MutationObserver(syncBgTheme).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    }

    // Stars: fixed random field, regenerated on resize.
    var stars = [];
    // Grain tile: pre-rendered once, tiled cheaply each frame.
    var grain = document.createElement("canvas");
    grain.width = 128; grain.height = 128;
    (function makeGrain() {
      var g = grain.getContext("2d");
      var d = g.createImageData(128, 128);
      for (var gi = 0; gi < d.data.length; gi += 4) {
        var v = Math.floor(Math.random() * 255);
        d.data[gi] = d.data[gi + 1] = d.data[gi + 2] = v;
        d.data[gi + 3] = 20;
      }
      g.putImageData(d, 0, 0);
    })();

    function sizeBg() {
      var r = bg.parentElement.getBoundingClientRect();
      DPR = Math.min(window.devicePixelRatio || 1, 1.5);
      BW = Math.max(1, Math.round(r.width));
      BH = Math.max(1, Math.round(r.height));
      bg.width = Math.round(BW * DPR);
      bg.height = Math.round(BH * DPR);
      stars = [];
      var n = Math.max(40, Math.min(220, Math.round((BW * BH) / 9000)));
      for (var i = 0; i < n; i++) {
        stars.push({
          x: Math.random(),
          y: Math.random() * 0.68,
          r: 0.4 + Math.random() * 1.1,
          p: Math.random() * 6.28
        });
      }
    }

    /* ---------- shared scene helpers ---------- */
    function skyWash(stops) {
      var g = bctx.createLinearGradient(0, 0, 0, BH);
      for (var i = 0; i < stops.length; i++) g.addColorStop(stops[i][0], stops[i][1]);
      bctx.fillStyle = g;
      bctx.fillRect(0, 0, BW, BH);
    }
    function starLayer(t, alphaMul, maxY, drift) {
      for (var i = 0; i < stars.length; i++) {
        var s = stars[i];
        if (s.y > maxY) continue;
        var sx = s.x * BW - (px - 0.5) * (drift || 10);
        var sy = s.y * BH;
        var tw = 0.35 + 0.65 * Math.abs(Math.sin(t * 0.9 + s.p));
        var a = alphaMul * tw;
        if (a < 0.03) continue;
        bctx.fillStyle = lightBg
          ? "rgba(150,30,110," + a.toFixed(2) + ")"
          : "rgba(255,240,248," + a.toFixed(2) + ")";
        var r = s.r * (lightBg ? 0.9 : 1);
        bctx.fillRect(sx, sy, r, r);
      }
    }
    function grainPass(t) {
      bctx.save();
      bctx.globalAlpha = lightBg ? 0.5 : 0.7;
      var gox = Math.round((t * 5) % 128), goy = Math.round((t * 3) % 128);
      for (var gx = -128; gx < BW + 128; gx += 128) {
        for (var gy = -128; gy < BH + 128; gy += 128) {
          bctx.drawImage(grain, gx + gox - 64, gy + goy - 64);
        }
      }
      bctx.restore();
    }
    function vignettePass(darkA, lightA) {
      var vg = bctx.createRadialGradient(BW / 2, BH * 0.55, Math.min(BW, BH) * 0.35, BW / 2, BH * 0.55, Math.max(BW, BH) * 0.75);
      vg.addColorStop(0, "rgba(0,0,0,0)");
      vg.addColorStop(1, lightBg ? "rgba(120,20,80," + lightA + ")" : "rgba(0,0,0," + darkA + ")");
      bctx.fillStyle = vg;
      bctx.fillRect(0, 0, BW, BH);
    }
    function clickRings() {
      for (var i = 0; i < bursts.length; i++) {
        var bu = bursts[i];
        bctx.beginPath();
        bctx.arc(bu.x, bu.y, bu.r, 0, 6.2832);
        bctx.strokeStyle = lightBg
          ? "rgba(214,10,140," + (0.5 * bu.a).toFixed(2) + ")"
          : "rgba(255,120,195," + (0.55 * bu.a).toFixed(2) + ")";
        bctx.lineWidth = 2;
        bctx.stroke();
      }
    }

    /* ---------- hero background: perspective grid floor ---------- */
    function drawBg(t) {
      bctx.setTransform(DPR, 0, 0, DPR, 0, 0);
      if (lightBg) skyWash([[0, "#FBF7FC"], [0.55, "#F4E8F1"], [1, "#E9D2E4"]]);
      else skyWash([[0, "#050309"], [0.55, "#0B0412"], [1, "#140410"]]);
      bctx.globalAlpha = 0.25 + 0.75 * introT;
      var hy = BH * 0.6;
      starLayer(t, lightBg ? 0.55 : 0.7, (hy - 14) / BH, 10);
      var vpx = BW * 0.5 + (px - 0.5) * 30;
      var line = lightBg ? "190,10,120" : "255,110,190";
      bctx.lineWidth = 1;
      for (var i = -8; i <= 8; i++) {
        bctx.beginPath();
        bctx.moveTo(vpx + i * 26, hy);
        bctx.lineTo(vpx + i * 150, BH);
        bctx.strokeStyle = "rgba(" + line + ",0.28)";
        bctx.stroke();
      }
      var off = (t * 0.35) % 1;
      for (var j = 0; j < 9; j++) {
        var f = (j + off) / 9;
        var y = hy + (BH - hy) * f * f;
        bctx.beginPath();
        bctx.moveTo(0, y);
        bctx.lineTo(BW, y);
        bctx.strokeStyle = "rgba(" + line + "," + (0.08 + f * 0.3).toFixed(2) + ")";
        bctx.stroke();
      }
      var hg = bctx.createLinearGradient(0, hy - 30, 0, hy + 30);
      var hc = lightBg ? "230,0,122" : "255,120,195";
      hg.addColorStop(0, "rgba(" + hc + ",0)");
      hg.addColorStop(0.5, "rgba(" + hc + ",0.5)");
      hg.addColorStop(1, "rgba(" + hc + ",0)");
      bctx.fillStyle = hg;
      bctx.fillRect(0, hy - 30, BW, 60);
      clickRings();
      grainPass(t);
      vignettePass(0.4, 0.1);
      bctx.globalAlpha = 1;
    }

    var last = 0, tAcc = 0;
    function loop(now) {
      if (!running) return;
      var dt = Math.min(0.05, (now - last) / 1000 || 0.016);
      last = now;
      if (!reduce) tAcc += dt * 0.5;   // slow, calm drift (linear)
      // Ease parallax toward the pointer (or back to center).
      var tx = mouse.inside ? mouse.x : 0.5;
      var k = 1 - Math.exp(-dt / 0.35);
      px += (tx - px) * k;
      if (introT < 1) introT = Math.min(1, introT + dt / 1.6);
      for (var i = bursts.length - 1; i >= 0; i--) {
        bursts[i].r += dt * 380;
        bursts[i].a -= dt * 1.3;
        if (bursts[i].a <= 0) bursts.splice(i, 1);
      }
      drawBg(tAcc);
      requestAnimationFrame(loop);
    }

    bg.parentElement.addEventListener("pointermove", function (e) {
      var r = bg.getBoundingClientRect();
      mouse.x = (e.clientX - r.left) / Math.max(1, r.width);
      mouse.inside = true;
    });
    bg.parentElement.addEventListener("pointerleave", function () { mouse.inside = false; });
    bg.parentElement.addEventListener("pointerdown", function (e) {
      var r = bg.getBoundingClientRect();
      bursts.push({ x: e.clientX - r.left, y: e.clientY - r.top, r: 0, a: 1 });
      if (bursts.length > 4) bursts.shift();
    });

    // Pause offscreen.
    if ("IntersectionObserver" in window) {
      new IntersectionObserver(function (entries) {
        var vis = entries.some(function (en) { return en.isIntersecting; });
        if (vis && !running) { running = true; last = performance.now(); requestAnimationFrame(loop); }
        else if (!vis) running = false;
      }).observe(bg);
    }

    sizeBg();
    window.addEventListener("resize", sizeBg);
    drawBg(0);
    if (!reduce) requestAnimationFrame(loop);
  }

  /* ---------- dashboard 3D tilt + glare (pointer only, no touch) ---------- */
  (function dashTilt() {
    var wrap = document.querySelector(".dash-tilt");
    var card = document.getElementById("dash-3d");
    var glare = document.getElementById("dash-glare");
    if (!wrap || !card) return;
    if (reduce) return;
    if (!window.matchMedia || !matchMedia("(hover:hover) and (pointer:fine)").matches) return;
    var rx = 0, ry = 0, tx = 0, ty = 0, gx = 0, gy = 0, tgx = 0, tgy = 0;
    var raf = 0, live = false;
    function tick() {
      rx += (tx - rx) * 0.08;
      ry += (ty - ry) * 0.08;
      gx += (tgx - gx) * 0.1;
      gy += (tgy - gy) * 0.1;
      card.style.transform = "rotateX(" + rx.toFixed(2) + "deg) rotateY(" + ry.toFixed(2) + "deg)";
      if (glare) glare.style.transform = "translate(" + gx.toFixed(1) + "px," + gy.toFixed(1) + "px)";
      var settled = Math.abs(tx - rx) < 0.01 && Math.abs(ty - ry) < 0.01;
      if (live && !settled) {
        raf = requestAnimationFrame(tick);
      } else {
        raf = 0;
        if (!live) {
          card.style.transform = "";
          if (glare) glare.style.transform = "";
        }
      }
    }
    function wake() {
      if (!raf) raf = requestAnimationFrame(tick);
    }
    wrap.addEventListener("pointermove", function (e) {
      var r = wrap.getBoundingClientRect();
      var nx = (e.clientX - r.left) / Math.max(1, r.width) - 0.5;
      var ny = (e.clientY - r.top) / Math.max(1, r.height) - 0.5;
      tx = -ny * 5;
      ty = nx * 7;
      tgx = nx * r.width * 0.25;
      tgy = ny * r.height * 0.25;
      live = true;
      wake();
    });
    wrap.addEventListener("pointerleave", function () {
      tx = 0; ty = 0; tgx = 0; tgy = 0;
      live = false;
      wake();
    });
  })();

  /* SMIL dots are declarative and cheap, but they ignore
     prefers-reduced-motion — freeze them when motion is reduced. */
  if (reduce) {
    document.querySelectorAll(".conn svg").forEach(function (svg) {
      if (svg.pauseAnimations) svg.pauseAnimations();
    });
  }

  /* ---------- footer year ---------- */
  document.querySelectorAll("[data-year]").forEach(function (el) {
    el.textContent = new Date().getFullYear();
  });
})();
