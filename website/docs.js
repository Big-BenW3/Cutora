/* Cutora docs helpers: live sidebar search. Theme toggle stays inline per page. */
(function () {
  "use strict";

  /* ---------- sidebar search ---------- */
  var input = document.getElementById("docs-search");
  var sidebar = document.querySelector(".sidebar");
  if (!input || !sidebar) return;

  var links = Array.prototype.slice.call(sidebar.querySelectorAll("a"));
  var note = document.createElement("div");
  note.className = "search-empty";
  note.textContent = "No matches in this sidebar.";
  note.hidden = true;
  sidebar.appendChild(note);

  // Group headers to hide when all their links are filtered out.
  var groups = [];
  Array.prototype.forEach.call(sidebar.children, function (child) {
    if (child.tagName === "H5") {
      groups.push({ head: child, links: [] });
    } else if (child.tagName === "A" && groups.length) {
      groups[groups.length - 1].links.push(child);
    }
  });

  function run(q) {
    q = q.trim().toLowerCase();
    var shown = 0;
    links.forEach(function (a) {
      var hit = !q || a.textContent.toLowerCase().indexOf(q) !== -1;
      a.classList.toggle("hide", !hit);
      if (hit) shown++;
    });
    groups.forEach(function (g) {
      var any = g.links.some(function (a) { return !a.classList.contains("hide"); });
      g.head.classList.toggle("hide", !any);
    });
    note.hidden = shown !== 0;
    input.setAttribute("aria-label", shown + " matching docs links");
  }

  var t = null;
  input.addEventListener("input", function () {
    if (t) clearTimeout(t);
    t = setTimeout(function () { run(input.value); }, 90);
  });
  input.addEventListener("keydown", function (e) {
    if (e.key === "Enter") {
      var first = sidebar.querySelector("a:not(.hide)");
      if (first) window.location.href = first.getAttribute("href");
    }
    if (e.key === "Escape") {
      input.value = "";
      run("");
      input.blur();
    }
  });
  // "/" focuses search from anywhere on docs pages.
  document.addEventListener("keydown", function (e) {
    if (e.key === "/" && !/^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName)) {
      e.preventDefault();
      input.focus();
    }
  });
})();
