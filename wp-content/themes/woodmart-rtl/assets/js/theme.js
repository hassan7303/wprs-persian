(function () {
  "use strict";
  function onReady(fn) {
    if (document.readyState !== "loading") fn();
    else document.addEventListener("DOMContentLoaded", fn);
  }

  onReady(function () {
    // Mobile burger / header nav
    var burger = document.querySelector(".wd-nav-burger");
    var nav = document.querySelector(".wd-header-nav");
    var closeSide = document.querySelector(".wd-close-side");
    function setNavOpen(open) {
      if (nav) nav.classList.toggle("wd-opened", open);
      if (burger) burger.setAttribute("aria-expanded", open ? "true" : "false");
      if (closeSide) closeSide.classList.toggle("wd-opened", open);
      document.body.classList.toggle("wd-side-opened", open);
    }
    if (burger) {
      burger.addEventListener("click", function (e) {
        e.preventDefault();
        var open = !(nav && nav.classList.contains("wd-opened"));
        setNavOpen(open);
      });
    }
    if (closeSide) {
      closeSide.addEventListener("click", function () {
        setNavOpen(false);
      });
    }

    // Scroll to top
    var top = document.querySelector(".scrollToTop");
    if (top) {
      window.addEventListener("scroll", function () {
        top.style.display = window.scrollY > 400 ? "flex" : "none";
      });
      top.addEventListener("click", function (e) {
        e.preventDefault();
        window.scrollTo({ top: 0, behavior: "smooth" });
      });
    }

    // Product / Woo tabs
    document.querySelectorAll(".wc-tabs a, .wd-tabs .tabs a").forEach(function (link) {
      link.addEventListener("click", function (e) {
        var href = link.getAttribute("href");
        if (!href || href.charAt(0) !== "#") return;
        e.preventDefault();
        var wrap = link.closest(".woocommerce-tabs, .wd-tabs");
        if (!wrap) return;
        wrap.querySelectorAll(".tabs li").forEach(function (li) {
          li.classList.remove("active");
        });
        if (link.parentElement) link.parentElement.classList.add("active");
        wrap.querySelectorAll(".woocommerce-Tabs-panel, .panel").forEach(function (panel) {
          var show = "#" + panel.id === href;
          panel.hidden = !show;
          panel.classList.toggle("active", show);
        });
      });
    });

    // Categories dropdown opener
    document.querySelectorAll(".menu-opener").forEach(function (opener) {
      opener.addEventListener("click", function (e) {
        var parent = opener.closest(".wd-header-cats");
        if (!parent) return;
        e.preventDefault();
        parent.classList.toggle("wd-opened");
      });
    });
  });
})();
