// Bir sese tıklanınca sayfa o sesin rengini ve yüzünü alır.
const hero = document.getElementById("hero");
const face = document.getElementById("face");
const tiles = [...document.querySelectorAll("[data-v]")];
const picture = (id) => face.src.replace(/[^/]+$/, id + ".webp");
for (const tile of tiles) {
  const load = () => { new Image().src = picture(tile.dataset.v); };
  tile.addEventListener("pointerenter", load, { once: true });
  tile.addEventListener("focus", load, { once: true });
  tile.addEventListener("click", async () => {
    const next = new Image();
    next.src = picture(tile.dataset.v);
    for (const t of tiles) t.setAttribute("aria-pressed", String(t === tile));
    await next.decode().catch(() => {});
    if (tile.getAttribute("aria-pressed") !== "true") return;
    face.src = next.src;
    hero.className = "hero v-" + tile.dataset.v;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    hero.scrollIntoView({ behavior: still ? "auto" : "smooth" });
  });
}
