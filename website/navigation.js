// Keep the links in the HTML so they also work without JavaScript.
(function () {
  const menu = document.querySelector(".top .menu");
  const nav = document.getElementById("mainnav");
  const header = menu.closest(".top");
  const narrow = window.matchMedia("(max-width: 820px)");

  // The Android landing page also serves the root of a separate hostname.
  // Its relative home and section links must leave that hostname.
  const androidRoot = location.hostname === "android.xjtu-launcher.cn" && location.pathname === "/";
  if (androidRoot) {
    for (const link of document.querySelectorAll('a[href^="../"]')) {
      if (link.pathname.startsWith("/android/")) continue;
      link.href = new URL(link.getAttribute("href"), "https://xjtu-launcher.cn/");
    }
  }

  function close() {
    menu.setAttribute("aria-expanded", "false");
  }

  menu.addEventListener("click", () => {
    menu.setAttribute("aria-expanded", String(menu.getAttribute("aria-expanded") !== "true"));
  });
  nav.addEventListener("click", close);
  for (const event of ["click", "focusin"]) {
    document.addEventListener(event, (e) => {
      if (!header.contains(e.target)) close();
    });
  }
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && menu.getAttribute("aria-expanded") === "true") {
      close();
      menu.focus();
    }
  });
  narrow.addEventListener("change", close);
  window.addEventListener("pageshow", close);
  header.classList.add("has-menu");

  // Only homepage section links affect the header. Q&A anchors stay on Q&A.
  function highlight() {
    const page = androidRoot ? "/android/" : location.pathname.replace(/index\.html$/, "");
    const links = Array.from(nav.querySelectorAll("a"));
    const here = links.filter((link) =>
      link.origin === location.origin && link.pathname.replace(/index\.html$/, "") === page
    );
    const current = here.find((link) => link.hash === location.hash)
      || here.find((link) => !link.hash);
    for (const link of links) {
      if (link === current) link.setAttribute("aria-current", link.hash ? "location" : "page");
      else link.removeAttribute("aria-current");
    }
  }
  highlight();
  window.addEventListener("hashchange", highlight);
})();
