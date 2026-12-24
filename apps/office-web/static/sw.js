/* Service worker for the Divine Office PWA.
 *
 * Served at /sw.js by the server, which stamps the version placeholder
 * below with a hash of the binary + data directory. A deploy that changes anything affecting
 * rendered pages therefore changes this file, reinstalls the worker, and
 * starts a fresh cache. The pages the previous cache held are carried into it
 * when the server says they are unchanged (fetchPage), so a deploy downloads
 * only the pages it changed.
 *
 * Static assets are referenced with ?v=STAMP, a hash of each file's content
 * (the same URLs pages and style.css use; the server fills ASSET_STAMPS
 * below). A deploy that changes CSS or JS changes its URL, so cache-first
 * cannot pair a new page with a previous stylesheet — the main risk during
 * active development — while an unchanged font or image keeps its URL and is
 * carried into the new cache instead of downloaded again.
 *
 * Page strategy (per URL class):
 *   - Dated hours, /?date=YYYY-MM-DD, ordo pages (/calendar/YYYY, /MM, /all),
 *     /reminders, /about →
 *     stale-while-revalidate (serve precache immediately, refresh in background).
 *   - Undated /, /lauds, /calendar → redirect to today's dated equivalent so
 *     navigation shares the same cache keys the precache fills.
 *   - /lauds?date=D → redirect to /lauds/D (canonical dated path).
 *   - /static/* → cache-first on versioned URLs.
 *
 * A page the cache does not hold waits for the network, however slow the
 * server is: the offline page answers only when the fetch fails (as it does
 * at once with no connection), when the device reports itself offline, or
 * after PAGE_NETWORK_GIVE_UP_MS. A held page is never kept waiting on a slow
 * or hung network: stale-while-revalidate serves it at once, and the other
 * pages fall back to it after PAGE_NETWORK_TIMEOUT_MS.
 *
 * Install only precaches the shell + today so skipWaiting is not blocked on
 * the full 14-day window; activate claims quickly, then app message + free
 * precacheUpcoming fill the rest. Within one version a page's liturgical
 * content cannot change, so the daily top-up fetches only days not yet
 * cached; stale-while-revalidate refreshes the rest as they are opened.
 */

var VERSION = "__VERSION__";
var CACHE = "office-" + VERSION;
var META_CACHE = "office-meta";
var PRECACHE_DAYS = 14;
// How long a page the cache holds a copy of waits on the network before the
// copy is served (network-first pages; stale-while-revalidate serves its copy
// at once).
var PAGE_NETWORK_TIMEOUT_MS = 2500;
// How long a page the cache does not hold waits before the offline page. Far
// shorter than this, a slow server reads as no connection: a page beyond the
// precached fortnight took longer than 2.5 s to compose, the reader was shown
// "not saved" while online, and a reload found the page the abandoned fetch
// had saved meanwhile.
var PAGE_NETWORK_GIVE_UP_MS = 30000;
var HOURS = ["lauds", "prime", "terce", "sext", "none", "vespers", "compline"];
var ASSET_Q = "?v=" + VERSION;
// Filled by the server: "/static/path": "content stamp" for every asset.
var ASSET_STAMPS = {/*__ASSET_STAMPS__*/};
var DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
var HOUR_DATED_RE = /^\/(lauds|prime|terce|sext|none|vespers|compline)\/(\d{4}-\d{2}-\d{2})$/;
// A year's frontispiece, one of its months, or the whole year.
var CALENDAR_RE = /^\/calendar\/\d{4}(?:\/(?:0[1-9]|1[0-2]|all))?$/;
// The server's /offline notice, saved with the shell so it wears the reader's theme
// and menu, answered as 503. Before the shell is saved, a plain copy of its words.
var OFFLINE_PATH = "/offline";

function assetURL(path) {
  return path + (ASSET_STAMPS[path] ? "?v=" + ASSET_STAMPS[path] : ASSET_Q);
}

// Match style.css's choice on the registering page (app.js).
function textureURL(path) {
  return assetURL(self.location.search === "?fallback" ? path : path.replace(/\.(jpg|png)$/, ".webp"));
}

var CORE_ASSETS = [
  assetURL("/static/style.css"),
  assetURL("/static/app.js"),
  assetURL("/static/chant.js"),
  assetURL("/static/leader.js"),
  assetURL("/static/favicon.svg"),
  assetURL("/static/manifest.webmanifest"),
  assetURL("/static/icons/icon-192.png"),
  assetURL("/static/icons/icon-512.png"),
  // style.css requests these with the same stamps (the server stamps its
  // url()s at build). The -ext faces load only for rare characters, so they
  // are cached when first used rather than precached.
  assetURL("/static/fonts/eb-garamond-regular.woff2"),
  assetURL("/static/fonts/eb-garamond-italic.woff2"),
  assetURL("/static/fonts/eb-garamond-bold.woff2"),
  assetURL("/static/fonts/noto-sans-symbols-cross.woff2"),
  // The limewash wall (portrait for phones, wide crop for large screens), the
  // phone panel's mirrored tile of it, the softened copies behind wide hours'
  // prayer and the Apse vault's leaf mask;
  // precache them all so an installed app looks the same offline whatever it
  // is opened on.
  textureURL("/static/plaster.jpg"),
  textureURL("/static/plaster-panel.jpg"),
  textureURL("/static/plaster-wide.jpg"),
  textureURL("/static/plaster-soft.jpg"),
  textureURL("/static/plaster-wide-soft.jpg"),
  textureURL("/static/leaf.png"),
  // Home's painted materials (tools/genpaint.py) and, by night on a phone,
  // the apse's sky and its stars (tools/genplaster.py --sky-of,
  // tools/genstars.py).
  textureURL("/static/pigment.png"),
  textureURL("/static/tablet.png"),
  textureURL("/static/gild.png"),
  textureURL("/static/sky-wash.jpg"),
  assetURL("/static/ornaments/stars.json"),
  assetURL("/static/ornaments/sky-tile.svg"),
  // The painted ornaments style.css masks its colours through
  // (tools/genornaments.py).
  assetURL("/static/ornaments/consecration.svg"),
  assetURL("/static/ornaments/cross.svg"),
  assetURL("/static/ornaments/sun.svg"),
  assetURL("/static/ornaments/moon.svg"),
  assetURL("/static/ornaments/vault.svg"),
  assetURL("/static/ornaments/powder.svg"),
  assetURL("/static/ornaments/quatrefoil.svg"),
  assetURL("/static/ornaments/tailpiece.svg")
];

// networkFetch bypasses the browser HTTP cache so install/precache/SWR always
// stores the bytes the origin serves for this deploy (not a pre-deploy disk
// entry under an unversioned HTML URL).
function networkFetch(req) {
  return fetch(req, { cache: "reload" });
}

// revalidate asks the network for a page the cache holds, naming the copy held
// by its ETag: the server answers 304 Not Modified, composing and sending
// nothing, while the page is unchanged (a 304 is not ok, so putIfOk keeps the
// copy). A copy without a tag is fetched whole, as networkFetch does.
function revalidate(req, cached) {
  var tag = cached.headers.get("ETag");
  if (!tag) {
    return networkFetch(req);
  }
  // Redirects stay unfollowed, as for the navigation itself: a page that now
  // redirects is not stored under its old key.
  return fetch(req.url, { headers: { "If-None-Match": tag }, cache: "no-store", credentials: "same-origin", redirect: "manual" });
}

function isCacheable(resp) {
  // An origin response may explicitly prohibit storage, and redirected responses
  // (e.g. from unpadded-date URLs) must never be stored under navigation keys.
  var cacheControl = resp && resp.headers && resp.headers.get("Cache-Control");
  return Boolean(resp && resp.ok && !resp.redirected && !(cacheControl && /(^|,)\s*no-store(?:\s*,|$)/i.test(cacheControl)));
}

function putIfOk(cache, req, resp) {
  if (isCacheable(resp)) {
    return cache.put(req, resp.clone()).then(function () {
      return resp;
    });
  }
  return Promise.resolve(resp);
}

// fetchPage stores a page in this version's bucket and resolves to whether it
// was saved. A copy that an earlier version's bucket still holds (they are
// dropped only once the fortnight is filled) is asked after by its ETag, whose
// second half names the page's bytes: the server answers 304 Not Modified when
// a deploy left the page as it was (etag.rs), and the copy is carried over
// rather than downloaded again.
function fetchPage(cache, u) {
  return caches.match(u).then(function (held) {
    if (!held) {
      return networkFetch(u).then(function (resp) {
        return putIfOk(cache, u, resp).then(function () {
          return isCacheable(resp);
        });
      });
    }
    return revalidate(new Request(u), held).then(function (resp) {
      if (resp.status === 304) {
        return cache.put(u, retagged(held, resp)).then(function () {
          return true;
        });
      }
      return putIfOk(cache, u, resp).then(function () {
        return isCacheable(resp);
      });
    });
  });
}

// retagged is a held copy under the tag a 304 gave it, as a 304 updates a
// stored response's headers: a copy carried from an earlier build then names
// this build's context, which the server answers before composing the page.
function retagged(held, notModified) {
  var tag = notModified.headers.get("ETag");
  if (!tag) {
    return held;
  }
  var headers = new Headers(held.headers);
  headers.set("ETag", tag);
  return new Response(held.body, { status: held.status, statusText: held.statusText, headers: headers });
}

// The buckets older than this version, which activate lists and the top-up
// drops once their pages are carried over or fetched. Only buckets listed at
// activation are dropped: an older worker still finishing a run must never
// drop the bucket a newer one is installing.
var OLD_BUCKETS_KEY = "/__old-buckets";

function listOldBuckets() {
  return caches.keys().then(function (names) {
    var old = names.filter(function (name) {
      return name !== CACHE && name !== META_CACHE;
    });
    return caches.open(META_CACHE).then(function (meta) {
      return meta.put(OLD_BUCKETS_KEY, new Response(JSON.stringify({ version: VERSION, buckets: old })));
    });
  });
}

function dropOldBuckets() {
  return caches.open(META_CACHE).then(function (meta) {
    return meta.match(OLD_BUCKETS_KEY).then(function (resp) {
      return resp ? resp.json() : null;
    }).then(function (list) {
      if (!list || list.version !== VERSION) {
        return;
      }
      return Promise.all(list.buckets.map(function (name) {
        return name !== CACHE ? caches.delete(name) : false;
      })).then(function () {
        return meta.delete(OLD_BUCKETS_KEY);
      });
    });
  });
}

function precacheURLs(cache, urls) {
  return Promise.all(urls.map(function (u) {
    return fetchPage(cache, u).catch(function () {
      // Offline or transient failure during install: runtime path / next sync fills in.
    });
  }));
}

// precacheAssets fills the new bucket with the shell's stamped assets. A
// stamped URL names exact bytes, so a copy in any cache — the previous
// deploy's bucket included — is reused, and a miss may come from the HTTP
// cache the first page view just filled; only new content is downloaded.
function precacheAssets(cache, urls) {
  return Promise.all(urls.map(function (u) {
    return caches.match(u).then(function (held) {
      if (held) {
        return cache.put(u, held);
      }
      return fetch(u).then(function (resp) {
        return putIfOk(cache, u, resp);
      });
    }).catch(function () {
      // Offline or transient failure during install: cacheFirst fills in.
    });
  }));
}

function todayShellURLs() {
  var today = localDateSlug(new Date());
  var urls = ["/?date=" + today, "/reminders", "/about", OFFLINE_PATH];
  for (var h = 0; h < HOURS.length; h++) {
    urls.push("/" + HOURS[h] + "/" + today);
  }
  urls.push(ordoMonthPath(today));
  return urls;
}

// ordoMonthPath is the ordo page for a day's month.
function ordoMonthPath(slug) {
  return "/calendar/" + slug.slice(0, 4) + "/" + slug.slice(5, 7);
}

// The chant engine and its lyric metrics are fetched only by a reader who
// shows a score, so they are not precached; but a reader who has them keeps
// them across deploys, as offline scores need them. carryAssets copies what a
// cache holds and fetches nothing.
var CARRIED_ASSETS = [assetURL("/static/neuma.mjs"), assetURL("/static/neuma.wasm"), assetURL("/static/fonts/eb-garamond-lyrics.nmet")];

function carryAssets(cache, urls) {
  return Promise.all(urls.map(function (u) {
    return caches.match(u).then(function (held) {
      return held ? cache.put(u, held) : undefined;
    }).catch(function () {});
  }));
}

function precacheCore(cache) {
  return Promise.all([
    precacheAssets(cache, CORE_ASSETS),
    carryAssets(cache, CARRIED_ASSETS),
    precacheURLs(cache, todayShellURLs()),
  ]);
}

self.addEventListener("install", function (event) {
  // Only shell + today: do not block skipWaiting on the full 14-day window.
  event.waitUntil(
    caches.open(CACHE).then(function (cache) {
      return precacheCore(cache);
    }).then(function () {
      return self.skipWaiting();
    })
  );
});

self.addEventListener("activate", function (event) {
  // Claim quickly; do not extend activate with the full 14-day precache (browsers
  // may kill long activate). precacheUpcoming is kicked fire-and-forget; the
  // page also posts {type:"precache"} after registration.
  // The previous version's bucket stays until precacheUpcoming has carried
  // its unchanged pages over (fetchPage), and is dropped when that run ends.
  event.waitUntil(
    listOldBuckets().then(function () {
      return self.clients.claim();
    }).then(function () {
      precacheUpcoming();
    })
  );
});

// localDateSlug formats a date as YYYY-MM-DD in the device's local timezone
// (toISOString would shift the day near midnight).
function localDateSlug(d) {
  var m = String(d.getMonth() + 1);
  var day = String(d.getDate());
  return d.getFullYear() + "-" + (m.length < 2 ? "0" + m : m) + "-" + (day.length < 2 ? "0" + day : day);
}

function addUniqueURL(urls, candidate) {
  if (candidate && urls.indexOf(candidate) < 0) {
    urls.push(candidate);
  }
}

// normalizePathname strips a trailing slash (except root) so classification
// and cache keys match precache entries.
function normalizePathname(pathname) {
  if (pathname.length > 1 && pathname.charAt(pathname.length - 1) === "/") {
    return pathname.slice(0, -1);
  }
  return pathname;
}

// datedEquivalent returns the stable dated cache key for undated or alternate
// forms, or null when the URL is already canonical / not mappable.
function datedEquivalent(url) {
  var today = localDateSlug(new Date());
  var path = normalizePathname(url.pathname);
  var qDate = url.searchParams.get("date");
  var leader = url.searchParams.get("form");
  var formQuery = ["private", "deacon", "priest"].indexOf(leader) >= 0 ? "?form=" + leader : "";

  if (path === "/") {
    if (!qDate) {
      return "/?date=" + today + formQuery.replace("?", "&");
    }
    return null;
  }

  // Bare hour shell: /lauds or /lauds?date=YYYY-MM-DD → /lauds/DATE
  if (HOURS.indexOf(path.replace(/^\//, "")) >= 0) {
    var hour = path.replace(/^\//, "");
    if (qDate && DATE_RE.test(qDate)) {
      return "/" + hour + "/" + qDate + formQuery;
    }
    if (!qDate) {
      return "/" + hour + "/" + today + formQuery;
    }
    // Invalid ?date= — let the server render an error.
    return null;
  }

  if (path === "/calendar") {
    // Mirror the server: today's month, anchored at today.
    return ordoMonthPath(today) + formQuery + "#d-" + today;
  }
  return null;
}

// isSWRPage is true for URLs the precache fills and that are safe to serve
// from the versioned Cache bucket immediately (revalidated in background).
function isSWRPage(url) {
  var path = normalizePathname(url.pathname);
  if (path === "/reminders" || path === "/about") {
    return true;
  }
  if (path === "/" && DATE_RE.test(url.searchParams.get("date") || "")) {
    return true;
  }
  if (HOUR_DATED_RE.test(path)) {
    return true;
  }
  if (CALENDAR_RE.test(path)) {
    return true;
  }
  return false;
}

// canonicalCacheKey is the string key used when storing SWR responses so
// trailing-slash and theme variants land on the same precache entry.
function canonicalCacheKey(url) {
  var path = normalizePathname(url.pathname);
  if (path === "/reminders" || path === "/about") {
    return path;
  }
  if (path === "/" && DATE_RE.test(url.searchParams.get("date") || "")) {
    return "/?date=" + url.searchParams.get("date");
  }
  var hourMatch = path.match(HOUR_DATED_RE);
  if (hourMatch) {
    return "/" + hourMatch[1] + "/" + hourMatch[2];
  }
  if (CALENDAR_RE.test(path)) {
    return path;
  }
  // A feast's page is one page whichever day or month of the ordo opened it
  // (`?from=` names only the way back), so one copy serves them all offline.
  if (path.indexOf("/feast/") === 0) {
    return path;
  }
  return path + url.search;
}

// fallbackURLs returns cache candidates for offline / cold-miss recovery.
function fallbackURLs(url) {
  var urls = [];
  var path = normalizePathname(url.pathname);
  var dated = datedEquivalent(url);
  if (dated) {
    // Cache Storage keys do not include the hash.
    addUniqueURL(urls, dated.split("#")[0]);
  }
  var canonical = canonicalCacheKey(url);
  if (canonical) {
    addUniqueURL(urls, canonical);
  }
  // Trailing-slash twin of dated hour/calendar.
  if (path !== url.pathname) {
    addUniqueURL(urls, path + (url.search || ""));
  }
  if (url.searchParams.get("theme")) {
    var plain = new URL(url.href);
    plain.searchParams.delete("theme");
    plain.pathname = normalizePathname(plain.pathname);
    addUniqueURL(urls, plain.pathname + plain.search);
  }
  return urls;
}

function cacheMatchFirst(cache, candidates) {
  if (candidates.length === 0) {
    return Promise.resolve(undefined);
  }
  return cache.match(candidates[0]).then(function (cached) {
    if (cached) {
      return cached;
    }
    return cacheMatchFirst(cache, candidates.slice(1));
  });
}

function fetchWithTimeout(req, timeoutMS) {
  if ("AbortController" in self) {
    var controller = new AbortController();
    var timer = setTimeout(function () {
      controller.abort();
    }, timeoutMS);
    return fetch(req, { signal: controller.signal, cache: "reload" }).then(function (resp) {
      clearTimeout(timer);
      return resp;
    }).catch(function (err) {
      clearTimeout(timer);
      throw err;
    });
  }

  return Promise.race([
    networkFetch(req),
    new Promise(function (_, reject) {
      setTimeout(function () {
        reject(new Error("network timeout"));
      }, timeoutMS);
    })
  ]);
}

function offlineResponse() {
  return caches.open(CACHE).then(function (cache) {
    return cache.match(OFFLINE_PATH);
  }).then(function (saved) {
    return saved ? saved.text() : null;
  }).then(function (body) {
    return new Response(body || offlineFallback(), {
      status: 503,
      headers: { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store" }
    });
  }, function () {
    return new Response(offlineFallback(), {
      status: 503,
      headers: { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store" }
    });
  });
}

function offlineFallback() {
  return "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"UTF-8\">" +
    "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">" +
    "<meta name=\"robots\" content=\"noindex\">" +
    "<meta name=\"theme-color\" content=\"#faf3e9\">" +
    "<title>You’re offline — Daily Office</title>" +
    "<link rel=\"stylesheet\" href=\"" + assetURL("/static/style.css") + "\">" +
    "<link rel=\"icon\" type=\"image/svg+xml\" href=\"" + assetURL("/static/favicon.svg") + "\">" +
    "<script src=\"" + assetURL("/static/app.js") + "\" defer></script></head><body class=\"page-notice\">" +
    "<a class=\"skip-link\" href=\"#main-content\">Skip to content</a>" +
    "<header class=\"site-header\"><div class=\"site-nav-shell\">" +
    "<a class=\"site-brand\" href=\"/\" data-nav=\"home\"><span aria-hidden=\"true\">✠</span> Daily Office</a>" +
    "<nav class=\"site-nav\" aria-label=\"Primary\">" +
    "<a href=\"/calendar\" data-nav=\"calendar\">Ordo</a>" +
    "<a href=\"/reminders\">Reminders</a>" +
    "<a href=\"/about\">About</a></nav>" +
    "</div></header><main id=\"main-content\"><div class=\"not-found\">" +
    "<h1>You’re offline</h1>" +
    "<p class=\"not-found-msg\">This page hasn’t been saved on this device. The hours of the next two weeks, " +
    "and the pages you’ve opened lately, are here without a connection.</p>" +
    "<p class=\"not-found-home\"><a href=\"/\" data-nav=\"home\">Go to today’s hours</a></p>" +
    "</div></main></body></html>";
}

// cacheFirst serves a cached static asset immediately when present, otherwise
// fetches from the network and stores the result. Safe only because asset URLs
// include ?v=VERSION: a deploy changes the URL, so a new page never reuses a
// previous deploy's CSS/JS cache entry under the same key.
function cacheFirst(req) {
  return caches.open(CACHE).then(function (cache) {
    return cache.match(req).then(function (cached) {
      if (cached) {
        return cached;
      }
      return networkFetch(req).then(function (resp) {
        return putIfOk(cache, req, resp);
      });
    });
  });
}

// staleWhileRevalidate serves a cached page immediately and refreshes it from
// the network in the background. Safe for dated liturgical pages within a
// versioned Cache bucket: only this version's bucket is read, and a page is
// carried into it from an earlier one only when the server says its bytes are
// unchanged, so HTML never pairs with the previous deploy's CSS. Revalidation always uses cache:"reload"
// so a post-deploy HTML body is not re-poisoned from the browser HTTP cache.
function staleWhileRevalidate(req, url) {
  return caches.open(CACHE).then(function (cache) {
    var storeKey = canonicalCacheKey(url);
    var candidates = fallbackURLs(url);
    addUniqueURL(candidates, storeKey);
    // Prefer exact request match first when present.
    candidates.unshift(req);

    return cacheMatchFirst(cache, candidates).then(function (cached) {
      if (cached) {
        var copy = cached.clone();
        revalidate(req, cached).then(function (resp) {
          return resp.status === 304 ? cache.put(storeKey, retagged(copy, resp)) : putIfOk(cache, storeKey, resp);
        }).catch(function () {});
        return cached;
      }
      // Cold miss: one fetch, waited for (see pageFromNetwork).
      return pageFromNetwork(req, cache, candidates, storeKey);
    });
  });
}

// pageFromNetwork answers a page from the network, storing it under storeKey.
// It falls back to the first cached candidate when the fetch fails, when the
// device reports itself offline, or after PAGE_NETWORK_TIMEOUT_MS; with no
// cached candidate it keeps waiting, and the offline page answers only a
// failed fetch or one PAGE_NETWORK_GIVE_UP_MS old. A fetch outlived by a
// cached answer still stores what it brings.
function pageFromNetwork(req, cache, candidates, storeKey) {
  function cachedOrOffline() {
    return cacheMatchFirst(cache, candidates).then(function (cached) {
      return cached || offlineResponse();
    });
  }
  if (self.navigator && self.navigator.onLine === false) {
    return cachedOrOffline();
  }
  return new Promise(function (resolve) {
    var settled = false;
    function settle(resp) {
      if (!settled) {
        settled = true;
        resolve(resp);
      }
    }
    var timer = setTimeout(function () {
      cacheMatchFirst(cache, candidates).then(function (cached) {
        if (cached) {
          settle(cached);
        }
      }).catch(function () {});
    }, PAGE_NETWORK_TIMEOUT_MS);
    fetchWithTimeout(req, PAGE_NETWORK_GIVE_UP_MS).then(function (resp) {
      return putIfOk(cache, storeKey, resp);
    }).then(function (resp) {
      clearTimeout(timer);
      settle(resp);
    }, function () {
      clearTimeout(timer);
      if (!settled) {
        cachedOrOffline().then(settle);
      }
    });
  });
}

// redirectToDated sends undated/alternate navigations to the dated cache key the
// precache fills, so start_url "/" and bare /lauds share keys with SWR pages.
function redirectToDated(url, datedPath) {
  return Response.redirect(new URL(datedPath, url.origin).href, 302);
}

// networkFirstWithFallback is retained for non-dated pages that are not SWR
// targets (feast pages, errors, odd paths).
function networkFirstWithFallback(req, url) {
  return caches.open(CACHE).then(function (cache) {
    var candidates = fallbackURLs(url);
    candidates.push(req);
    return pageFromNetwork(req, cache, candidates, canonicalCacheKey(url) || req);
  });
}

self.addEventListener("fetch", function (event) {
  var req = event.request;
  if (req.method !== "GET") {
    return;
  }
  var url = new URL(req.url);
  if (url.origin !== self.location.origin) {
    return;
  }

  // Static assets: cache-first on versioned URLs (see cacheFirst).
  if (url.pathname.indexOf("/static/") === 0) {
    event.respondWith(cacheFirst(req));
    return;
  }

  // The worker itself is never cached.
  if (url.pathname === "/sw.js") {
    return;
  }

  // Metrics, the date picker's marks and the unlinked report must never
  // enter Cache Storage; offline, the picker's days are plain.
  if (url.pathname.indexOf("/api/") === 0 || url.pathname === "/admin/usage") {
    return;
  }

  // The unlisted previews (Matins) are network only: never offered offline.
  if (url.pathname.indexOf("/preview/") === 0) {
    return;
  }

  // ICS feed is personalized and always network.
  if (url.pathname === "/office.ics") {
    return;
  }

  // Undated / alternate forms → dated URL (same keys as precache + SWR).
  var dated = datedEquivalent(url);
  if (dated) {
    event.respondWith(redirectToDated(url, dated));
    return;
  }

  // Dated hours, dated home, ordo pages, reminders: serve cache first.
  if (isSWRPage(url)) {
    event.respondWith(staleWhileRevalidate(req, url));
    return;
  }

  // Anything else: network with offline fallback.
  event.respondWith(networkFirstWithFallback(req, url));
});

// uncachedURLs keeps the URLs this version's bucket does not hold yet.
function uncachedURLs(cache, urls) {
  return Promise.all(urls.map(function (u) {
    return cache.match(u).then(function (held) {
      return held ? null : u;
    });
  })).then(function (missing) {
    return missing.filter(Boolean);
  });
}

// fetchInBatches fetches URLs a few at a time, caching successes and
// resolving to whether every URL was stored.
function fetchInBatches(cache, urls, batchSize) {
  if (urls.length === 0) {
    return Promise.resolve(true);
  }
  var batch = urls.slice(0, batchSize);
  var rest = urls.slice(batchSize);
  return Promise.all(batch.map(function (u) {
    return fetchPage(cache, u).catch(function () {
      // Offline or transient failure: skip; next sync will retry.
      return false;
    });
  })).then(function (saved) {
    var batchOk = saved.every(Boolean);
    return fetchInBatches(cache, rest, batchSize).then(function (restOk) {
      return batchOk && restOk;
    });
  });
}

// pruneOldPages deletes cached dated pages older than today.
function pruneOldPages(cache, today) {
  return cache.keys().then(function (keys) {
    return Promise.all(keys.map(function (req) {
      var m = new URL(req.url).pathname.match(/(\d{4}-\d{2}-\d{2})/) ||
        new URL(req.url).search.match(/date=(\d{4}-\d{2}-\d{2})/);
      if (m && m[1] < today) {
        return cache.delete(req);
      }
      return Promise.resolve(false);
    }));
  });
}

// precacheUpcoming fetches the home page and all seven hours for the next
// PRECACHE_DAYS days, at most once per day per worker version.
// One top-up at a time: activation starts one and every page that registers
// asks for one, and the day's stamp is written only when a run ends, so later
// asks join the run in flight rather than fetching the same pages again (#831).
var precacheRun = null;

function precacheUpcoming() {
  if (!precacheRun) {
    precacheRun = runPrecache().then(function () {
      precacheRun = null;
    }, function () {
      precacheRun = null;
    });
  }
  return precacheRun;
}

function runPrecache() {
  var today = localDateSlug(new Date());
  var stampKey = "/__precache-stamp";
  var stampValue = VERSION + ":" + today;

  return caches.open(META_CACHE).then(function (meta) {
    return meta.match(stampKey).then(function (resp) {
      return resp ? resp.text() : "";
    }).then(function (existing) {
      if (existing === stampValue) {
        return dropOldBuckets();
      }
      return caches.open(CACHE).then(function (cache) {
        var urls = [];
        var ordo = [];
        var d = new Date();
        for (var i = 0; i < PRECACHE_DAYS; i++) {
          var slug = localDateSlug(d);
          urls.push("/?date=" + slug);
          // Each month the window touches, and its year's frontispiece.
          addUniqueURL(ordo, ordoMonthPath(slug));
          addUniqueURL(ordo, "/calendar/" + slug.slice(0, 4));
          for (var h = 0; h < HOURS.length; h++) {
            urls.push("/" + HOURS[h] + "/" + slug);
          }
          d.setDate(d.getDate() + 1);
        }
        // The ordo's few pages first, so the offline Ordo is ready soonest.
        urls = ordo.concat(urls);
        urls.push("/reminders", "/about", OFFLINE_PATH);
        return pruneOldPages(cache, today).then(function () {
          return uncachedURLs(cache, urls);
        }).then(function (missing) {
          return fetchInBatches(cache, missing, 6);
        });
      }).then(function (complete) {
        if (!complete) {
          return;
        }
        return meta.put(stampKey, new Response(stampValue)).then(dropOldBuckets);
      });
    });
  });
}

self.addEventListener("message", function (event) {
  if (event.data && event.data.type === "precache") {
    event.waitUntil(precacheUpcoming());
  }
});
