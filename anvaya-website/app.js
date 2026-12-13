(() => {
  "use strict";

  const fmtEur = (n) =>
    new Intl.NumberFormat("fr-FR", {
      style: "currency",
      currency: "EUR",
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
    }).format(n);

  const fmtInt = (n) => new Intl.NumberFormat("fr-FR").format(Math.round(n));

  /* =========================================================
   * 1. Mobile Navigation Drawer
   * ======================================================= */
  const mobileBtn = document.getElementById("mobile-menu-toggle");
  const mobileDrawer = document.getElementById("mobile-drawer");
  if (mobileBtn && mobileDrawer) {
    const setMenu = (open) => {
      mobileDrawer.hidden = !open;
      mobileBtn.setAttribute("aria-expanded", String(open));
    };
    mobileBtn.addEventListener("click", () => setMenu(mobileDrawer.hidden));
    mobileDrawer.querySelectorAll("a").forEach((link) => {
      link.addEventListener("click", () => setMenu(false));
    });
  }

  /* =========================================================
   * 2. Hero App Preview Tabs
   * ======================================================= */
  const screenTriggers = document.querySelectorAll("[data-screen]");
  const screenPanels = document.querySelectorAll("[data-screen-panel]");

  function activateScreen(name) {
    screenTriggers.forEach((btn) => {
      const match = btn.dataset.screen === name;
      btn.classList.toggle("is-active", match);
      if (btn.getAttribute("role") === "tab") {
        btn.setAttribute("aria-selected", String(match));
      }
    });
    screenPanels.forEach((panel) => {
      panel.classList.toggle("is-active", panel.dataset.screenPanel === name);
    });
  }

  screenTriggers.forEach((btn) => {
    btn.addEventListener("click", () => activateScreen(btn.dataset.screen));
  });

  // Live quote status filter in Mon Tableau
  const quoteFilters = document.querySelectorAll("[data-quote-filter]");
  const quoteRows = document.querySelectorAll("#hero-quotes-body tr");
  quoteFilters.forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.quoteFilter;
      quoteFilters.forEach((b) => b.classList.toggle("is-active", b === btn));
      quoteRows.forEach((row) => {
        row.hidden = target !== "all" && row.dataset.status !== target;
      });
    });
  });

  /* =========================================================
   * 3. Configurator Model Switcher (1. Ordinateur, 2. BTP, 3. Vélo)
   * ======================================================= */
  const cfgModelTabs = document.querySelectorAll("[data-cfg-model]");
  const cfgModelPanels = document.querySelectorAll("[data-cfg-panel]");

  cfgModelTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.cfgModel;
      cfgModelTabs.forEach((t) => {
        const active = t.dataset.cfgModel === target;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });
      cfgModelPanels.forEach((p) => {
        p.classList.toggle("is-active", p.dataset.cfgPanel === target);
      });
    });
  });

  /* =========================================================
   * 4. CONFIGURATOR #1: ORDINATEUR (src-tauri/donnees/configurateur-pc.json)
   * ======================================================= */
  const PC_DATA = {
    base: { vente: 89, achat: 35, delai: 5 },
    cpu: {
      "cpu-r5-7600": { label: "AMD Ryzen 5 7600", vente: 219, achat: 175, socket: "am5", socketLabel: "AM5", conso: 65, igpu: true },
      "cpu-r7-7800x3d": { label: "AMD Ryzen 7 7800X3D", vente: 409, achat: 330, socket: "am5", socketLabel: "AM5", conso: 120, igpu: true },
      "cpu-i5-14400f": { label: "Intel Core i5-14400F", vente: 189, achat: 150, socket: "lga1700", socketLabel: "LGA 1700", conso: 65, igpu: false },
      "cpu-i7-14700k": { label: "Intel Core i7-14700K", vente: 409, achat: 330, socket: "lga1700", socketLabel: "LGA 1700", conso: 125, igpu: true },
    },
    cm: {
      "cm-b650m": { label: "Carte mère B650M", vente: 149, achat: 120, socket: "am5", ddr: "ddr5", ddrLabel: "DDR5", format: "matx", formatLabel: "Micro-ATX" },
      "cm-x670e": { label: "Carte mère X670E", vente: 289, achat: 230, socket: "am5", ddr: "ddr5", ddrLabel: "DDR5", format: "atx", formatLabel: "ATX" },
      "cm-b760m-d4": { label: "Carte mère B760M", vente: 119, achat: 95, socket: "lga1700", ddr: "ddr4", ddrLabel: "DDR4", format: "matx", formatLabel: "Micro-ATX" },
      "cm-z790": { label: "Carte mère Z790", vente: 259, achat: 210, socket: "lga1700", ddr: "ddr5", ddrLabel: "DDR5", format: "atx", formatLabel: "ATX" },
    },
    ram: {
      "ram-d4-8": { label: "Barrette DDR4 8 Go", vente: 22, achat: 16, ddr: "ddr4" },
      "ram-d4-16": { label: "Barrette DDR4 16 Go", vente: 38, achat: 28, ddr: "ddr4" },
      "ram-d5-16": { label: "Barrette DDR5 16 Go", vente: 52, achat: 40, ddr: "ddr5" },
      "ram-d5-32": { label: "Barrette DDR5 32 Go", vente: 96, achat: 75, ddr: "ddr5" },
    },
    ssd: {
      "ssd-1t": { label: "SSD NVMe 1 To", vente: 72, achat: 55 },
      "ssd-2t": { label: "SSD NVMe 2 To", vente: 135, achat: 105 },
      "ssd-4t": { label: "SSD NVMe 4 To", vente: 269, achat: 215 },
    },
    gpu: {
      integre: { label: "Graphique intégré", vente: 0, achat: 0, conso: 0 },
      "gpu-4060": { label: "GeForce RTX 4060 8 Go", vente: 319, achat: 260, conso: 115 },
      "gpu-7800xt": { label: "Radeon RX 7800 XT 16 Go", vente: 529, achat: 430, conso: 263 },
      "gpu-4080s": { label: "GeForce RTX 4080 Super 16 Go", vente: 1049, achat: 860, conso: 320 },
    },
    alim: {
      "alim-550": { label: "Alimentation 550 W 80+ Bronze", vente: 65, achat: 50, puissance: 550 },
      "alim-750": { label: "Alimentation 750 W 80+ Gold", vente: 109, achat: 85, puissance: 750 },
      "alim-1000": { label: "Alimentation 1000 W 80+ Gold", vente: 179, achat: 140, puissance: 1000 },
    },
    boitier: {
      "boi-compact": { label: "Boîtier compact micro-ATX", vente: 59, achat: 45, accepteAtx: false },
      "boi-moyen": { label: "Boîtier moyen tour ATX", vente: 89, achat: 70, accepteAtx: true },
      "boi-silence": { label: "Boîtier moyen tour ATX silencieux", vente: 135, achat: 105, accepteAtx: true },
    },
    os: {
      aucun: { label: "Sans système", vente: 0, achat: 0 },
      windows: { label: "Windows 11 Famille", vente: 129, achat: 95 },
    },
  };

  const pcState = {
    cpu: "cpu-r5-7600",
    cm: "cm-b650m",
    ramQty: 2,
    ram: "ram-d5-16",
    ssd: "ssd-1t",
    gpu: "integre",
    alim: "alim-750",
    boitier: "boi-moyen",
    os: "aucun",
  };

  function syncPcButtons(group, currentValue, isAvailableFn) {
    const container = document.querySelector(`[data-pc="${group}"]`);
    if (!container) return;
    container.querySelectorAll(".choice").forEach((btn) => {
      const val = btn.dataset.value;
      const ok = isAvailableFn ? isAvailableFn(val) : true;
      btn.disabled = !ok;
      btn.classList.toggle("is-selected", val === currentValue);
    });
  }

  function evaluatePc() {
    const notices = [];
    const cpu = PC_DATA.cpu[pcState.cpu];

    // 1. Filter motherboards by CPU socket
    const cmValid = (id) => PC_DATA.cm[id].socket === cpu.socket;
    if (!cmValid(pcState.cm)) {
      const next = Object.keys(PC_DATA.cm).find(cmValid);
      notices.push(`Carte mère adaptée automatiquement au socket ${cpu.socketLabel}.`);
      pcState.cm = next;
    }
    const cm = PC_DATA.cm[pcState.cm];

    // 2. Filter RAM by motherboard DDR type
    const ramValid = (id) => PC_DATA.ram[id].ddr === cm.ddr;
    if (!ramValid(pcState.ram)) {
      const next = Object.keys(PC_DATA.ram).find(ramValid);
      notices.push(`Mémoire adaptée automatiquement en ${cm.ddrLabel}.`);
      pcState.ram = next;
    }
    const ram = PC_DATA.ram[pcState.ram];

    // 3. Filter GPU (integrated only if CPU has iGPU)
    const gpuValid = (id) => id !== "integre" || cpu.igpu;
    if (!gpuValid(pcState.gpu)) {
      notices.push(`${cpu.label} n'a pas de circuit graphique intégré : RTX 4060 sélectionnée.`);
      pcState.gpu = "gpu-4060";
    }
    const gpu = PC_DATA.gpu[pcState.gpu];

    // 4. Filter PSU by power budget (cpu + gpu + 150 W margin)
    const powerRequired = cpu.conso + gpu.conso + 150;
    const alimValid = (id) => PC_DATA.alim[id].puissance >= powerRequired;
    if (!alimValid(pcState.alim)) {
      const next = Object.keys(PC_DATA.alim).find(alimValid) || "alim-1000";
      notices.push(`Alimentation relevée pour couvrir ${powerRequired} W (avec 150 W de marge).`);
      pcState.alim = next;
    }
    const alim = PC_DATA.alim[pcState.alim];

    // 5. Filter Case by motherboard form factor
    const boitierValid = (id) => cm.format === "matx" || PC_DATA.boitier[id].accepteAtx;
    if (!boitierValid(pcState.boitier)) {
      notices.push(`Boîtier moyen tour sélectionné pour la carte mère au format ${cm.formatLabel}.`);
      pcState.boitier = "boi-moyen";
    }
    const boitier = PC_DATA.boitier[pcState.boitier];
    const ssd = PC_DATA.ssd[pcState.ssd];
    const os = PC_DATA.os[pcState.os];

    // Sync button states
    syncPcButtons("cpu", pcState.cpu);
    syncPcButtons("cm", pcState.cm, cmValid);
    syncPcButtons("ram", pcState.ram, ramValid);
    syncPcButtons("ssd", pcState.ssd);
    syncPcButtons("gpu", pcState.gpu, gpuValid);
    syncPcButtons("alim", pcState.alim, alimValid);
    syncPcButtons("boitier", pcState.boitier, boitierValid);
    syncPcButtons("os", pcState.os);

    // Blocking rule: RTX 4080 Super + Compact case
    const blockedCompact = pcState.gpu === "gpu-4080s" && pcState.boitier === "boi-compact";
    const compactBtn = document.querySelector('[data-pc="boitier"] [data-value="boi-compact"]');
    if (compactBtn) compactBtn.classList.toggle("is-invalid", blockedCompact);

    // Totals
    const lines = [
      ["Montage & tests atelier (PC-SUR-MESURE)", fmtEur(PC_DATA.base.vente)],
      [cpu.label, fmtEur(cpu.vente)],
      [`${cm.label} (${cm.socketLabel}, ${cm.ddrLabel})`, fmtEur(cm.vente)],
      [`${pcState.ramQty} × ${ram.label}`, fmtEur(ram.vente * pcState.ramQty)],
      [ssd.label, fmtEur(ssd.vente)],
    ];
    if (gpu.vente > 0) lines.push([gpu.label, fmtEur(gpu.vente)]);
    lines.push([alim.label, fmtEur(alim.vente)]);
    lines.push([boitier.label, fmtEur(boitier.vente)]);
    if (os.vente > 0) lines.push([os.label, fmtEur(os.vente)]);

    const totalHt =
      PC_DATA.base.vente +
      cpu.vente +
      cm.vente +
      ram.vente * pcState.ramQty +
      ssd.vente +
      gpu.vente +
      alim.vente +
      boitier.vente +
      os.vente;
    const totalCost =
      PC_DATA.base.achat +
      cpu.achat +
      cm.achat +
      ram.achat * pcState.ramQty +
      ssd.achat +
      gpu.achat +
      alim.achat +
      boitier.achat +
      os.achat;
    const marginPct = ((totalHt - totalCost) / totalHt) * 100;

    // Render left compatibility board
    const cardsEl = document.getElementById("pc-compat-cards");
    if (cardsEl) {
      cardsEl.innerHTML = [
        ["Plateforme", `${cpu.socketLabel} · ${cm.ddrLabel}`, `${cm.label} (${cm.formatLabel})`],
        ["Mémoire", `${pcState.ramQty} × ${ram.label.replace("Barrette ", "")}`, `${pcState.ramQty * (ram.label.includes("32") ? 32 : ram.label.includes("16") ? 16 : 8)} Go au total`],
        ["Graphique", gpu.label, gpu.conso ? `TDP ${gpu.conso} W` : "Circuit intégré CPU"],
        ["Châssis & SSD", boitier.label.replace("Boîtier ", ""), ssd.label],
      ]
        .map(
          ([k, v, s]) =>
            `<div class="spec-chip"><span>${k}</span><strong>${v}</strong><small>${s}</small></div>`,
        )
        .join("");
    }

    const ratio = Math.min(100, Math.round((powerRequired / alim.puissance) * 100));
    const elWattBadge = document.getElementById("pc-watt-badge");
    const elPowerText = document.getElementById("pc-power-text");
    const elPowerFill = document.getElementById("pc-power-fill");
    if (elWattBadge) elWattBadge.textContent = `${powerRequired} W requis / ${alim.puissance} W`;
    if (elPowerText) elPowerText.textContent = `${cpu.conso} W CPU + ${gpu.conso} W GPU + 150 W = ${powerRequired} W / ${alim.puissance} W`;
    if (elPowerFill) {
      elPowerFill.style.width = `${ratio}%`;
      elPowerFill.classList.toggle("is-high", ratio > 75);
    }

    const elQuote = document.getElementById("pc-quote-text");
    const elPrix = document.getElementById("pc-prix-ht");
    const elCout = document.getElementById("pc-cout-ht");
    const elMarge = document.getElementById("pc-marge");
    const elAlerts = document.getElementById("pc-alerts");
    const elList = document.getElementById("pc-breakdown-list");

    if (elQuote) {
      elQuote.textContent = `PC sur mesure : ${cpu.label}, ${pcState.ramQty} × ${ram.label}, ${ssd.label}, ${gpu.label}`;
    }
    if (elPrix) elPrix.textContent = fmtEur(totalHt);
    if (elCout) elCout.textContent = fmtEur(totalCost);
    if (elMarge) elMarge.textContent = `${marginPct.toFixed(1).replace(".", ",")} %`;

    const alertsHtml = [];
    if (blockedCompact) {
      alertsHtml.push(
        `<div class="cfg-alert is-block">La RTX 4080 Super ne tient pas dans le boîtier compact : choisissez un moyen tour.</div>`,
      );
    }
    notices.forEach((msg) => {
      alertsHtml.push(`<div class="cfg-alert">${msg}</div>`);
    });
    if (elAlerts) elAlerts.innerHTML = alertsHtml.join("");
    if (elList) {
      elList.innerHTML = lines.map(([l, a]) => `<li><span>${l}</span><span>${a}</span></li>`).join("");
    }
  }

  document.querySelectorAll("[data-pc]").forEach((group) => {
    const key = group.dataset.pc;
    group.querySelectorAll(".choice").forEach((btn) => {
      btn.addEventListener("click", () => {
        if (btn.disabled) return;
        pcState[key] = btn.dataset.value;
        evaluatePc();
      });
    });
  });

  document.querySelectorAll("[data-pc-qty] [data-qty]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("[data-pc-qty] [data-qty]").forEach((b) => b.classList.remove("is-active"));
      btn.classList.add("is-active");
      pcState.ramQty = Number(btn.dataset.qty);
      evaluatePc();
    });
  });

  const pcResetBtn = document.getElementById("pc-reset");
  if (pcResetBtn) {
    pcResetBtn.addEventListener("click", () => {
      Object.assign(pcState, {
        cpu: "cpu-r5-7600",
        cm: "cm-b650m",
        ramQty: 2,
        ram: "ram-d5-16",
        ssd: "ssd-1t",
        gpu: "integre",
        alim: "alim-750",
        boitier: "boi-moyen",
        os: "aucun",
      });
      document.querySelectorAll("[data-pc-qty] [data-qty]").forEach((b) => {
        b.classList.toggle("is-active", b.dataset.qty === "2");
      });
      evaluatePc();
    });
  }

  evaluatePc();

  /* =========================================================
   * 5. CONFIGURATOR #2: BTP (Model FEN-BOIS)
   * ======================================================= */
  const PRICE_GRID_W = [800, 1200, 1800, 2400];
  const PRICE_GRID_H = [900, 1400, 1800, 2250];
  const PRICE_GRID = [
    [420, 520, 660, 820],
    [510, 640, 810, 990],
    [600, 750, 960, 1170],
    [710, 890, 1130, 1350],
  ];

  const ESSENCES = {
    chene: { label: "Chêne", color: "#c29968", delta: 0, costDelta: 0 },
    pin: { label: "Pin", color: "#dfbe8f", delta: -90, costDelta: -55 },
    meleze: { label: "Mélèze", color: "#c68356", delta: 50, costDelta: 30 },
  };

  const COULEURS_EXT = {
    naturel: { label: "Bois naturel", hex: null, delta: 0, costDelta: 0, delay: 0 },
    ral9016: { label: "Blanc RAL 9016", hex: "#f5f5f2", delta: 65, costDelta: 32, delay: 7 },
    ral7016: { label: "Gris RAL 7016", hex: "#383e42", delta: 65, costDelta: 32, delay: 7 },
  };

  const fenState = {
    essence: "chene",
    largeur: 1200,
    hauteur: 1450,
    vantaux: 2,
    imposte: "aucune",
    vitrage: "double",
    couleurExt: "naturel",
    poigneeCle: false,
    securite: false,
    croisillons: false,
    pose: false,
    vue: "interieur",
  };

  const elLargeur = document.getElementById("cfg-largeur");
  const elHauteur = document.getElementById("cfg-hauteur");
  const elLargeurOut = document.getElementById("cfg-largeur-out");
  const elHauteurOut = document.getElementById("cfg-hauteur-out");
  const elPoigneeCle = document.getElementById("cfg-poignee-cle");
  const elPoigneeNote = document.getElementById("cfg-poignee-note");
  const elSecurite = document.getElementById("cfg-securite");
  const elCroisillons = document.getElementById("cfg-croisillons");
  const elPose = document.getElementById("cfg-pose");
  const elSvgStage = document.getElementById("cfg-svg-stage");
  const elSurface = document.getElementById("cfg-surface");
  const elQuoteText = document.getElementById("cfg-quote-text");
  const elPrixHt = document.getElementById("cfg-prix-ht");
  const elCoutHt = document.getElementById("cfg-cout-ht");
  const elMarge = document.getElementById("cfg-marge");
  const elDelai = document.getElementById("cfg-delai");
  const elAlerts = document.getElementById("cfg-alerts");
  const elBreakdown = document.getElementById("cfg-breakdown-list");

  function lookupBasePrice(w, h) {
    const ci = PRICE_GRID_W.findIndex((limit) => w <= limit);
    const ri = PRICE_GRID_H.findIndex((limit) => h <= limit);
    return PRICE_GRID[ri === -1 ? 3 : ri][ci === -1 ? 3 : ci];
  }

  function renderJoinerySvg() {
    if (!elSvgStage) return;

    const W = fenState.largeur;
    const H = fenState.hauteur;
    const isExt = fenState.vue === "exterieur";
    const ess = ESSENCES[fenState.essence];
    const ext = COULEURS_EXT[fenState.couleurExt];
    const frameColor = isExt && ext.hex ? ext.hex : ess.color;
    const strokeDark = frameColor === "#383e42" ? "#18181b" : "#3f3f46";

    const glassFill = fenState.vitrage === "depoli" ? "#e4e4e7" : "#eef6ff";
    const dormant = 58;
    const ouvrant = 52;
    const traverse = 44;
    const imposteH = fenState.imposte === "aucune" ? 0 : Math.min(Math.round(H * 0.24), 420);

    const padLeft = 240;
    const padRight = 140;
    const padTop = 100;
    const padBottom = 210;
    const vbX = -padLeft;
    const vbY = -padTop;
    const vbW = W + padLeft + padRight;
    const vbH = H + padTop + padBottom;
    const trait = Math.max(4, Math.round(Math.max(W, H) * 0.003));
    const fontSize = Math.max(56, Math.round(Math.max(W, H) * 0.042));

    const parts = [];
    parts.push(
      `<rect x="0" y="0" width="${W}" height="${H}" fill="${frameColor}" stroke="${strokeDark}" stroke-width="${trait}" />`,
    );
    const jx = dormant;
    const jy = dormant;
    const jw = W - dormant * 2;
    const jh = H - dormant * 2;
    parts.push(
      `<rect x="${jx}" y="${jy}" width="${jw}" height="${jh}" fill="#27272a" fill-opacity="0.1" stroke="${strokeDark}" stroke-width="${trait * 0.65}" />`,
    );

    function drawGlass(gx, gy, gw, gh, withBars) {
      let s = `<rect x="${gx}" y="${gy}" width="${gw}" height="${gh}" fill="${glassFill}" stroke="${strokeDark}" stroke-width="${trait * 0.55}" />`;
      if (fenState.vitrage !== "depoli") {
        s += `<line x1="${gx + gw * 0.14}" y1="${gy + gh * 0.34}" x2="${gx + gw * 0.34}" y2="${gy + gh * 0.14}" stroke="#ffffff" stroke-opacity="0.9" stroke-width="${trait * 2}" stroke-linecap="round" />`;
      } else {
        s += `<line x1="${gx + gw * 0.2}" y1="${gy + gh * 0.3}" x2="${gx + gw * 0.8}" y2="${gy + gh * 0.3}" stroke="#a1a1aa" stroke-opacity="0.45" stroke-width="${trait}" stroke-dasharray="16 14" />`;
        s += `<line x1="${gx + gw * 0.2}" y1="${gy + gh * 0.55}" x2="${gx + gw * 0.8}" y2="${gy + gh * 0.55}" stroke="#a1a1aa" stroke-opacity="0.45" stroke-width="${trait}" stroke-dasharray="16 14" />`;
      }
      if (withBars && fenState.croisillons) {
        const bw = Math.max(18, Math.round(trait * 3));
        s += `<line x1="${gx + gw / 2}" y1="${gy}" x2="${gx + gw / 2}" y2="${gy + gh}" stroke="${frameColor}" stroke-width="${bw}" />`;
        s += `<line x1="${gx}" y1="${gy + gh / 3}" x2="${gx + gw}" y2="${gy + gh / 3}" stroke="${frameColor}" stroke-width="${bw}" />`;
        s += `<line x1="${gx}" y1="${gy + (gh * 2) / 3}" x2="${gx + gw}" y2="${gy + (gh * 2) / 3}" stroke="${frameColor}" stroke-width="${bw}" />`;
      }
      return s;
    }

    let sashY = jy;
    let sashH = jh;
    if (imposteH > 0) {
      const impH = imposteH - dormant;
      if (fenState.imposte === "soufflet") {
        parts.push(
          `<rect x="${jx}" y="${jy}" width="${jw}" height="${impH}" fill="${frameColor}" stroke="${strokeDark}" stroke-width="${trait * 0.75}" />`,
        );
        const gx = jx + ouvrant * 0.85;
        const gy = jy + ouvrant * 0.85;
        const gw = jw - ouvrant * 1.7;
        const gh = impH - ouvrant * 1.7;
        parts.push(drawGlass(gx, gy, gw, gh, false));
        parts.push(
          `<polyline points="${gx},${gy + gh} ${gx + gw / 2},${gy} ${gx + gw},${gy + gh}" fill="none" stroke="${strokeDark}" stroke-width="${trait * 0.7}" stroke-dasharray="${trait * 5} ${trait * 3.5}" />`,
        );
      } else {
        parts.push(drawGlass(jx, jy, jw, impH, false));
      }
      parts.push(
        `<rect x="${jx}" y="${jy + impH}" width="${jw}" height="${traverse}" fill="${frameColor}" stroke="${strokeDark}" stroke-width="${trait * 0.65}" />`,
      );
      sashY = jy + impH + traverse;
      sashH = jh - impH - traverse;
    }

    const count = fenState.vantaux;
    const gap = 12;
    const sashW = (jw - gap * (count - 1)) / count;
    const hasKey = fenState.poigneeCle || fenState.securite;

    for (let i = 0; i < count; i++) {
      const sx = jx + i * (sashW + gap);
      const sy = sashY;

      let kind = "oscillo_g";
      if (count === 2) kind = i === 0 ? "oscillo_g" : "francaise_d";
      else if (count === 3) kind = i === 0 ? "francaise_g" : i === 1 ? "fixe" : "oscillo_d";

      if (isExt) {
        if (kind === "oscillo_g") kind = "oscillo_d";
        else if (kind === "oscillo_d") kind = "oscillo_g";
        else if (kind === "francaise_g") kind = "francaise_d";
        else if (kind === "francaise_d") kind = "francaise_g";
      }

      if (kind === "fixe") {
        parts.push(drawGlass(sx, sy, sashW, sashH, true));
      } else {
        parts.push(
          `<rect x="${sx}" y="${sy}" width="${sashW}" height="${sashH}" fill="${frameColor}" stroke="${strokeDark}" stroke-width="${trait * 0.8}" />`,
        );
        const gx = sx + ouvrant;
        const gy = sy + ouvrant;
        const gw = sashW - ouvrant * 2;
        const gh = sashH - ouvrant * 2;
        parts.push(drawGlass(gx, gy, gw, gh, true));

        const symOpacity = isExt ? "0.32" : "0.65";
        const isLeft = kind.endsWith("_g");
        const hingeX = isLeft ? gx : gx + gw;
        const handleSideX = isLeft ? gx + gw : gx;
        parts.push(
          `<polyline points="${hingeX},${gy} ${handleSideX},${gy + gh / 2} ${hingeX},${gy + gh}" fill="none" stroke="${strokeDark}" stroke-opacity="${symOpacity}" stroke-width="${trait * 0.7}" />`,
        );
        if (kind.startsWith("oscillo")) {
          parts.push(
            `<polyline points="${gx},${gy + gh} ${gx + gw / 2},${gy} ${gx + gw},${gy + gh}" fill="none" stroke="${strokeDark}" stroke-opacity="${symOpacity}" stroke-width="${trait * 0.7}" stroke-dasharray="${trait * 5} ${trait * 3.5}" />`,
          );
        }

        if (!isExt) {
          const hx = isLeft ? sx + sashW - ouvrant * 0.5 : sx + ouvrant * 0.5;
          const hy = sy + sashH * 0.5;
          const hw = Math.max(15, Math.round(trait * 2.8));
          const hh = Math.max(88, Math.round(Math.min(sashH * 0.14, 126)));
          parts.push(
            `<rect x="${hx - hw / 2}" y="${hy - hh / 2}" width="${hw}" height="${hh}" rx="${hw / 2}" fill="#52525b" />`,
          );
          if (hasKey) {
            parts.push(
              `<circle cx="${hx}" cy="${hy + hh * 0.65}" r="${hw * 0.62}" fill="#d97706" stroke="#3f3f46" stroke-width="${trait * 0.45}" />`,
            );
          }
        }
      }
    }

    const dimColor = "#a1a1aa";
    const tick = fontSize * 0.3;

    const wy = H + 100;
    parts.push(`<line x1="0" y1="${wy}" x2="${W}" y2="${wy}" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(`<line x1="0" y1="${wy - tick}" x2="0" y2="${wy + tick}" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(`<line x1="${W}" y1="${wy - tick}" x2="${W}" y2="${wy + tick}" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(
      `<text x="${W / 2}" y="${wy + fontSize * 1.05}" font-size="${fontSize}" font-family="JetBrains Mono, monospace" text-anchor="middle" fill="#52525b">${fmtInt(W)} mm</text>`,
    );

    const hx = -110;
    parts.push(`<line x1="${hx}" y1="0" x2="${hx}" y2="${H}" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(`<line x1="${hx - tick}" y1="0" x2="${hx + tick}" y2="0" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(`<line x1="${hx - tick}" y1="${H}" x2="${hx + tick}" y2="${H}" stroke="${dimColor}" stroke-width="${trait * 0.6}" />`);
    parts.push(
      `<text x="${hx - fontSize * 0.9}" y="${H / 2}" font-size="${fontSize}" font-family="JetBrains Mono, monospace" text-anchor="middle" fill="#52525b" transform="rotate(-90 ${hx - fontSize * 0.9} ${H / 2})">${fmtInt(H)} mm</text>`,
    );

    if (imposteH > 0) {
      const rx = W + 60;
      parts.push(`<line x1="${rx}" y1="0" x2="${rx}" y2="${imposteH}" stroke="${dimColor}" stroke-width="${trait * 0.55}" />`);
      parts.push(`<line x1="${rx - tick * 0.8}" y1="0" x2="${rx + tick * 0.8}" y2="0" stroke="${dimColor}" stroke-width="${trait * 0.55}" />`);
      parts.push(`<line x1="${rx - tick * 0.8}" y1="${imposteH}" x2="${rx + tick * 0.8}" y2="${imposteH}" stroke="${dimColor}" stroke-width="${trait * 0.55}" />`);
      parts.push(
        `<text x="${rx + fontSize * 0.8}" y="${imposteH / 2}" font-size="${fontSize * 0.76}" font-family="JetBrains Mono, monospace" text-anchor="middle" fill="#71717a" transform="rotate(-90 ${rx + fontSize * 0.8} ${imposteH / 2})">${fmtInt(imposteH)}</text>`,
      );
    }

    elSvgStage.innerHTML = `<svg viewBox="${vbX} ${vbY} ${vbW} ${vbH}" role="img" aria-label="Élément BTP ${W} par ${H} mm, ${count} vantaux, vue ${fenState.vue}">${parts.join("")}</svg>`;
  }

  function evaluateJoinery() {
    const W = fenState.largeur;
    const H = fenState.hauteur;
    const areaM2 = (W * H) / 1_000_000;
    const ess = ESSENCES[fenState.essence];
    const ext = COULEURS_EXT[fenState.couleurExt];

    if (elPoigneeCle && elPoigneeNote) {
      if (fenState.securite) {
        elPoigneeCle.checked = true;
        elPoigneeCle.disabled = true;
        elPoigneeNote.textContent = "Fixé par sécurité renforcée (+ 15 €)";
      } else {
        elPoigneeCle.disabled = false;
        elPoigneeNote.textContent = "+ 15,00 €";
      }
    }
    const effectiveKeyHandle = fenState.securite || fenState.poigneeCle;

    const lines = [];
    const basePrice = lookupBasePrice(W, H);
    const baseCost = 150 + 210 * areaM2;
    let totalHt = basePrice;
    let totalCost = baseCost;
    let delayDays = 28;

    lines.push([`Base grille ${fmtInt(W)} × ${fmtInt(H)} mm`, fmtEur(basePrice)]);

    if (ess.delta !== 0) {
      totalHt += ess.delta;
      totalCost += ess.costDelta;
      lines.push([`Essence : ${ess.label}`, `${ess.delta > 0 ? "+ " : "− "}${fmtEur(Math.abs(ess.delta))}`]);
    }
    if (fenState.vantaux === 2) {
      totalHt += 120;
      totalCost += 68;
      lines.push(["Composition : 2 vantaux", "+ 120,00 €"]);
    } else if (fenState.vantaux === 3) {
      totalHt += 230;
      totalCost += 132;
      lines.push(["Composition : 3 vantaux", "+ 230,00 €"]);
    }
    if (fenState.imposte === "fixe") {
      totalHt += 95;
      totalCost += 52;
      lines.push(["Imposte fixe", "+ 95,00 €"]);
    } else if (fenState.imposte === "soufflet") {
      totalHt += 180;
      totalCost += 98;
      lines.push(["Imposte à soufflet", "+ 180,00 €"]);
    }
    if (fenState.vitrage === "triple") {
      const add = Math.round(95 * areaM2 * 100) / 100;
      totalHt += add;
      totalCost += add * 0.62;
      lines.push([`Triple vitrage (${areaM2.toFixed(2).replace(".", ",")} m²)`, `+ ${fmtEur(add)}`]);
    } else if (fenState.vitrage === "feuillete") {
      const add = Math.round(70 * areaM2 * 100) / 100;
      totalHt += add;
      totalCost += add * 0.6;
      lines.push([`Vitrage feuilleté (${areaM2.toFixed(2).replace(".", ",")} m²)`, `+ ${fmtEur(add)}`]);
    } else if (fenState.vitrage === "depoli") {
      totalHt += 40;
      totalCost += 22;
      lines.push(["Vitrage dépoli", "+ 40,00 €"]);
    }
    if (ext.delta > 0) {
      totalHt += ext.delta;
      totalCost += ext.costDelta;
      delayDays += ext.delay;
      lines.push([`Finition : ${ext.label}`, `+ ${fmtEur(ext.delta)}`]);
    }
    if (effectiveKeyHandle) {
      totalHt += 15;
      totalCost += 9;
      lines.push(["Poignée à clé (POI-FEN-CLE)", "+ 15,00 €"]);
    }
    if (fenState.securite) {
      totalHt += 85;
      totalCost += 46;
      lines.push(["Sécurité renforcée", "+ 85,00 €"]);
    }
    if (fenState.croisillons) {
      const add = 45 * fenState.vantaux;
      totalHt += add;
      totalCost += 22 * fenState.vantaux;
      lines.push([`Petits bois (× ${fenState.vantaux})`, `+ ${fmtEur(add)}`]);
    }
    if (fenState.pose) {
      const hours = Math.ceil(areaM2 * 1.5 + 1);
      totalHt += hours * 58;
      totalCost += hours * 34;
      lines.push([`Pose MO-POSE (${hours} h)`, `+ ${fmtEur(hours * 58)}`]);
    }

    const alerts = [];
    const blocked3 = fenState.vantaux === 3 && W < 1200;
    if (blocked3) alerts.push({ type: "is-block", text: "Blocage : 3 vantaux impossible sous 1 200 mm de largeur." });
    if (fenState.securite) alerts.push({ type: "is-info", text: "Règle « Sécurité renforcée » : la poignée à clé a été fixée automatiquement." });
    if (fenState.pose && areaM2 > 2.5) alerts.push({ type: "is-warn", text: `Surface de ${areaM2.toFixed(2).replace(".", ",")} m² avec pose : prévoir deux poseurs.` });

    const tile3 = document.querySelector('[data-control="vantaux"] [data-value="3"]');
    if (tile3) tile3.classList.toggle("is-invalid", blocked3);

    const marginPct = totalHt > 0 ? ((totalHt - totalCost) / totalHt) * 100 : 0;
    const weeks = Math.ceil(delayDays / 7);

    if (elLargeurOut) elLargeurOut.textContent = `${fmtInt(W)} mm`;
    if (elHauteurOut) elHauteurOut.textContent = `${fmtInt(H)} mm`;
    if (elSurface) elSurface.textContent = `${areaM2.toFixed(2).replace(".", ",")} m²`;
    if (elQuoteText) {
      const compLabel = fenState.vantaux === 1 ? "1 vantail" : `${fenState.vantaux} vantaux`;
      const impLabel = fenState.imposte === "aucune" ? "" : fenState.imposte === "fixe" ? " + imposte fixe" : " + imposte soufflet";
      elQuoteText.textContent = `Fenêtre bois ${ess.label} ${compLabel}${impLabel}, ${fmtInt(W)} × ${fmtInt(H)} mm`;
    }
    if (elPrixHt) elPrixHt.textContent = fmtEur(totalHt);
    if (elCoutHt) elCoutHt.textContent = fmtEur(totalCost);
    if (elMarge) elMarge.textContent = `${marginPct.toFixed(1).replace(".", ",")} %`;
    if (elDelai) elDelai.textContent = `${weeks} sem.`;
    if (elAlerts) elAlerts.innerHTML = alerts.map((a) => `<div class="cfg-alert ${a.type}">${a.text}</div>`).join("");
    if (elBreakdown) elBreakdown.innerHTML = lines.map(([l, a]) => `<li><span>${l}</span><span>${a}</span></li>`).join("");

    renderJoinerySvg();
  }

  document.querySelectorAll("[data-control]").forEach((group) => {
    const key = group.dataset.control;
    group.querySelectorAll(".choice").forEach((tile) => {
      tile.addEventListener("click", () => {
        group.querySelectorAll(".choice").forEach((t) => t.classList.remove("is-selected"));
        tile.classList.add("is-selected");
        fenState[key] = key === "vantaux" ? Number(tile.dataset.value) : tile.dataset.value;
        evaluateJoinery();
      });
    });
  });

  if (elLargeur) elLargeur.addEventListener("input", () => { fenState.largeur = Number(elLargeur.value); evaluateJoinery(); });
  if (elHauteur) elHauteur.addEventListener("input", () => { fenState.hauteur = Number(elHauteur.value); evaluateJoinery(); });
  if (elPoigneeCle) elPoigneeCle.addEventListener("change", () => { fenState.poigneeCle = elPoigneeCle.checked; evaluateJoinery(); });
  if (elSecurite) elSecurite.addEventListener("change", () => { fenState.securite = elSecurite.checked; evaluateJoinery(); });
  if (elCroisillons) elCroisillons.addEventListener("change", () => { fenState.croisillons = elCroisillons.checked; evaluateJoinery(); });
  if (elPose) elPose.addEventListener("change", () => { fenState.pose = elPose.checked; evaluateJoinery(); });

  document.querySelectorAll("[data-vue]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("[data-vue]").forEach((b) => b.classList.remove("is-active"));
      btn.classList.add("is-active");
      fenState.vue = btn.dataset.vue;
      renderJoinerySvg();
    });
  });

  const fenResetBtn = document.getElementById("fen-reset");
  if (fenResetBtn) {
    fenResetBtn.addEventListener("click", () => {
      Object.assign(fenState, {
        essence: "chene",
        largeur: 1200,
        hauteur: 1450,
        vantaux: 2,
        imposte: "aucune",
        vitrage: "double",
        couleurExt: "naturel",
        poigneeCle: false,
        securite: false,
        croisillons: false,
        pose: false,
        vue: "interieur",
      });
      if (elLargeur) elLargeur.value = "1200";
      if (elHauteur) elHauteur.value = "1450";
      if (elPoigneeCle) elPoigneeCle.checked = false;
      if (elSecurite) elSecurite.checked = false;
      if (elCroisillons) elCroisillons.checked = false;
      if (elPose) elPose.checked = false;
      document.querySelectorAll("[data-control]").forEach((g) => {
        const val = String(fenState[g.dataset.control]);
        g.querySelectorAll(".choice").forEach((c) => c.classList.toggle("is-selected", c.dataset.value === val));
      });
      document.querySelectorAll("[data-vue]").forEach((b) => b.classList.toggle("is-active", b.dataset.vue === "interieur"));
      evaluateJoinery();
    });
  }

  evaluateJoinery();

  /* =========================================================
   * 6. CONFIGURATOR #3: VÉLO (src-tauri/donnees/configurateur-velo.json)
   * ======================================================= */
  const VELO_DATA = {
    base: { vente: 890, achat: 420, delai: 14 },
    usage: {
      route: { label: "Route" },
      gravel: { label: "Gravel" },
      ville: { label: "Ville" },
    },
    cadre: {
      alu: { label: "Aluminium", vente: 0, achat: 0, delai: 0 },
      carbone: { label: "Carbone", vente: 900, achat: 460, delai: 14 },
    },
    couleur: {
      noir: { label: "Noir mat", hex: "#1f2124", vente: 0, achat: 0 },
      blanc: { label: "Blanc", hex: "#e5e5e0", vente: 0, achat: 0 },
      bleu: { label: "Bleu nuit", hex: "#1e3a5f", vente: 60, achat: 25 },
      rouge: { label: "Rouge vif", hex: "#b3261e", vente: 60, achat: 25 },
    },
    transmission: {
      "tra-105": { label: "Shimano 105 (2 × 12)", vente: 690, achat: 520, usage: "route" },
      "tra-ultegra": { label: "Shimano Ultegra Di2 (2 × 12)", vente: 1390, achat: 1050, usage: "route" },
      "tra-grx": { label: "Shimano GRX (1 × 11)", vente: 510, achat: 380, usage: "gravel" },
      "tra-nexus": { label: "Shimano Nexus 7", vente: 260, achat: 190, usage: "ville" },
    },
    roues: {
      "rou-route-alu": { label: "Roues route aluminium", vente: 240, achat: 180, usage: "route", deep: false },
      "rou-route-carb": { label: "Roues route carbone", vente: 890, achat: 650, usage: "route", deep: true },
      "rou-gravel": { label: "Roues gravel 700 × 40", vente: 290, achat: 220, usage: "gravel", deep: false },
      "rou-ville": { label: "Roues ville renforcées 700 × 35", vente: 160, achat: 120, usage: "ville", deep: false },
    },
    acc: {
      "acc-porte": { label: "Porte-bagages arrière", vente: 45, achat: 30 },
      "acc-garde": { label: "Garde-boue avant et arrière", vente: 35, achat: 25 },
      "acc-eclairage": { label: "Éclairage avant et arrière", vente: 65, achat: 45 },
      "acc-sacoche": { label: "Sacoche de cadre", vente: 39, achat: 28 },
    },
  };

  const veloState = {
    usage: "route",
    taille: 175,
    cadre: "alu",
    couleur: "noir",
    transmission: "tra-105",
    roues: "rou-route-alu",
    accessoires: new Set(),
  };

  function computeFrameSize(cm) {
    if (cm < 165) return { code: "S", label: "S (150 à 164 cm)" };
    if (cm < 178) return { code: "M", label: "M (165 à 177 cm)" };
    if (cm < 188) return { code: "L", label: "L (178 à 187 cm)" };
    return { code: "XL", label: "XL (188 à 200 cm)" };
  }

  function renderVeloSvg(sizeCode) {
    const stage = document.getElementById("velo-svg-stage");
    if (!stage) return;

    const frameHex = VELO_DATA.couleur[veloState.couleur].hex;
    const isLightFrame = veloState.couleur === "blanc";
    const frameOutline = isLightFrame ? "#71717a" : frameHex;
    const tireW = veloState.usage === "gravel" ? 10 : veloState.usage === "ville" ? 8 : 5.5;
    const deepRim = VELO_DATA.roues[veloState.roues].deep;

    const parts = [];
    // Ground reference line
    parts.push(`<line x1="36" y1="224" x2="364" y2="224" stroke="#d4d4d8" stroke-width="1.5" stroke-dasharray="4 4" />`);

    // Rear & front wheels
    const drawWheel = (cx, cy) => {
      let s = `<circle cx="${cx}" cy="${cy}" r="58" fill="none" stroke="#27272a" stroke-width="${tireW}" />`;
      s += `<circle cx="${cx}" cy="${cy}" r="${deepRim ? 47 : 51}" fill="none" stroke="${deepRim ? "#18181b" : "#a1a1aa"}" stroke-width="${deepRim ? 7 : 2.5}" />`;
      s += `<circle cx="${cx}" cy="${cy}" r="6" fill="#52525b" />`;
      // Minimal architectural spokes
      for (let a = 0; a < 180; a += 30) {
        const rad = (a * Math.PI) / 180;
        const r = deepRim ? 43 : 49;
        s += `<line x1="${cx - Math.cos(rad) * r}" y1="${cy - Math.sin(rad) * r}" x2="${cx + Math.cos(rad) * r}" y2="${cy + Math.sin(rad) * r}" stroke="#d4d4d8" stroke-width="1" />`;
      }
      return s;
    };
    parts.push(drawWheel(102, 162));
    parts.push(drawWheel(296, 162));

    // Fenders (Garde-boue)
    if (veloState.accessoires.has("acc-garde")) {
      parts.push(`<path d="M 46 144 A 62 62 0 0 1 154 128" fill="none" stroke="#52525b" stroke-width="3.5" stroke-linecap="round" />`);
      parts.push(`<path d="M 244 128 A 62 62 0 0 1 352 144" fill="none" stroke="#52525b" stroke-width="3.5" stroke-linecap="round" />`);
    }

    // Rear rack (Porte-bagages)
    if (veloState.accessoires.has("acc-porte")) {
      const rackColor = veloState.cadre === "carbone" ? "#dc2626" : "#52525b";
      parts.push(`<polyline points="62,92 128,92 102,162" fill="none" stroke="${rackColor}" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round" />`);
      parts.push(`<line x1="128" y1="92" x2="152" y2="96" stroke="${rackColor}" stroke-width="3" />`);
    }

    // Frame bag (Sacoche de cadre)
    if (veloState.accessoires.has("acc-sacoche")) {
      parts.push(`<polygon points="154,96 248,90 226,122 162,122" fill="#3f3f46" fill-opacity="0.88" rx="4" />`);
    }

    // Frame diamond (changes slightly with usage: lower top tube for Ville)
    const seatTopY = veloState.usage === "ville" ? 96 : 86;
    const headTopY = veloState.usage === "ville" ? 86 : 82;
    const frameTube = `stroke-linecap="round" stroke-linejoin="round"`;
    const tubeStroke = isLightFrame
      ? `<g stroke="#71717a" stroke-width="9.5" ${frameTube}>`
      : "";
    const drawTubes = (stroke, width) => `
      <g stroke="${stroke}" stroke-width="${width}" fill="none" ${frameTube}>
        <line x1="102" y1="162" x2="178" y2="164" />
        <line x1="102" y1="162" x2="154" y2="${seatTopY}" />
        <line x1="178" y1="164" x2="154" y2="${seatTopY}" />
        <line x1="154" y1="${veloState.usage === "ville" ? 114 : seatTopY}" x2="258" y2="${headTopY}" />
        <line x1="178" y1="164" x2="258" y2="${headTopY + 14}" />
        <line x1="255" y1="${headTopY - 4}" x2="296" y2="162" />
      </g>`;

    if (isLightFrame) parts.push(drawTubes("#a1a1aa", 9.5));
    parts.push(drawTubes(frameHex, 7));

    // Seatpost + saddle
    parts.push(`<line x1="154" y1="${seatTopY}" x2="147" y2="64" stroke="#3f3f46" stroke-width="4" stroke-linecap="round" />`);
    parts.push(`<path d="M 130 62 L 164 62" stroke="#18181b" stroke-width="5.5" stroke-linecap="round" />`);

    // Stem + handlebar (drop bars for Route/Gravel, flat city bar for Ville)
    parts.push(`<line x1="255" y1="${headTopY - 4}" x2="251" y2="66" stroke="#3f3f46" stroke-width="4.5" stroke-linecap="round" />`);
    if (veloState.usage === "ville") {
      parts.push(`<path d="M 251 66 L 236 62" stroke="#18181b" stroke-width="5" stroke-linecap="round" />`);
    } else {
      parts.push(`<path d="M 251 66 L 274 66 C 284 66, 286 78, 276 86 L 266 88" fill="none" stroke="#18181b" stroke-width="4.5" stroke-linecap="round" />`);
    }

    // Crankset
    parts.push(`<circle cx="178" cy="164" r="15" fill="#fff" stroke="#3f3f46" stroke-width="3" />`);
    parts.push(`<circle cx="178" cy="164" r="4" fill="#18181b" />`);

    // Lights (Éclairage)
    if (veloState.accessoires.has("acc-eclairage")) {
      parts.push(`<circle cx="272" cy="76" r="5" fill="#f59e0b" stroke="#18181b" stroke-width="1.5" />`);
      parts.push(`<circle cx="144" cy="76" r="4" fill="#dc2626" stroke="#18181b" stroke-width="1.5" />`);
    }

    // Frame size badge + spec tag
    parts.push(`<text x="198" y="42" font-size="13" font-family="JetBrains Mono, monospace" text-anchor="middle" fill="#71717a">CADRE ${sizeCode} · ${veloState.cadre.toUpperCase()} · ${veloState.taille} CM</text>`);

    stage.innerHTML = `<svg viewBox="0 0 400 245" role="img" aria-label="Vélo ${veloState.usage} taille ${sizeCode}">${parts.join("")}</svg>`;
  }

  function syncVeloButtons(group, currentValue, isAvailableFn) {
    const container = document.querySelector(`[data-velo="${group}"]`);
    if (!container) return;
    container.querySelectorAll(".choice").forEach((btn) => {
      const val = btn.dataset.value;
      const ok = isAvailableFn ? isAvailableFn(val) : true;
      btn.disabled = !ok;
      btn.classList.toggle("is-selected", val === currentValue);
    });
  }

  function evaluateVelo() {
    const notices = [];
    const size = computeFrameSize(veloState.taille);

    // Filter transmission and wheels by usage
    const traValid = (id) => VELO_DATA.transmission[id].usage === veloState.usage;
    if (!traValid(veloState.transmission)) {
      const next = Object.keys(VELO_DATA.transmission).find(traValid);
      notices.push(`Transmission adaptée à l'usage ${VELO_DATA.usage[veloState.usage].label}.`);
      veloState.transmission = next;
    }

    const rouesValid = (id) => VELO_DATA.roues[id].usage === veloState.usage;
    if (!rouesValid(veloState.roues)) {
      const next = Object.keys(VELO_DATA.roues).find(rouesValid);
      notices.push(`Roues adaptées à l'usage ${VELO_DATA.usage[veloState.usage].label}.`);
      veloState.roues = next;
    }

    syncVeloButtons("usage", veloState.usage);
    syncVeloButtons("cadre", veloState.cadre);
    syncVeloButtons("couleur", veloState.couleur);
    syncVeloButtons("transmission", veloState.transmission, traValid);
    syncVeloButtons("roues", veloState.roues, rouesValid);

    const cadre = VELO_DATA.cadre[veloState.cadre];
    const couleur = VELO_DATA.couleur[veloState.couleur];
    const tra = VELO_DATA.transmission[veloState.transmission];
    const roues = VELO_DATA.roues[veloState.roues];
    const usage = VELO_DATA.usage[veloState.usage];

    let totalHt = VELO_DATA.base.vente + cadre.vente + couleur.vente + tra.vente + roues.vente;
    let totalCost = VELO_DATA.base.achat + cadre.achat + couleur.achat + tra.achat + roues.achat;
    const delayDays = VELO_DATA.base.delai + cadre.delai;

    const lines = [
      ["Base montage vélo sur mesure (VELO-SM)", fmtEur(VELO_DATA.base.vente)],
    ];
    if (cadre.vente > 0) lines.push([`Cadre ${cadre.label}`, `+ ${fmtEur(cadre.vente)}`]);
    if (couleur.vente > 0) lines.push([`Peinture ${couleur.label}`, `+ ${fmtEur(couleur.vente)}`]);
    lines.push([tra.label, fmtEur(tra.vente)]);
    lines.push([roues.label, fmtEur(roues.vente)]);

    veloState.accessoires.forEach((code) => {
      const acc = VELO_DATA.acc[code];
      if (!acc) return;
      totalHt += acc.vente;
      totalCost += acc.achat;
      lines.push([acc.label, `+ ${fmtEur(acc.vente)}`]);
    });

    const alerts = [];
    if (veloState.cadre === "carbone" && veloState.accessoires.has("acc-porte")) {
      alerts.push({
        type: "is-block",
        text: "Un cadre carbone ne reçoit pas de porte-bagages : retirez-le ou choisissez l'aluminium.",
      });
    }
    if (veloState.usage === "ville" && !veloState.accessoires.has("acc-eclairage")) {
      alerts.push({
        type: "is-warn",
        text: "Un vélo de ville roule souvent de nuit : proposez l'éclairage avant et arrière.",
      });
    }
    notices.forEach((n) => alerts.push({ type: "is-info", text: n }));

    const marginPct = ((totalHt - totalCost) / totalHt) * 100;
    const weeks = Math.ceil(delayDays / 7);

    const elSizeBadge = document.getElementById("velo-size-badge");
    const elTailleOut = document.getElementById("velo-taille-out");
    const elCadreRule = document.getElementById("velo-cadre-rule");
    const elQuote = document.getElementById("velo-quote-text");
    const elPrix = document.getElementById("velo-prix-ht");
    const elCout = document.getElementById("velo-cout-ht");
    const elMarge = document.getElementById("velo-marge");
    const elDelai = document.getElementById("velo-delai");
    const elVAlerts = document.getElementById("velo-alerts");
    const elList = document.getElementById("velo-breakdown-list");

    if (elSizeBadge) elSizeBadge.textContent = `Taille ${size.code} (${veloState.taille} cm)`;
    if (elTailleOut) elTailleOut.textContent = `${veloState.taille} cm → Cadre ${size.code}`;
    if (elCadreRule) elCadreRule.textContent = `Cadre fixé automatiquement : ${size.label}`;
    if (elQuote) {
      elQuote.textContent = `Vélo ${usage.label} sur mesure, cadre ${cadre.label} taille ${size.label}, ${couleur.label}`;
    }
    if (elPrix) elPrix.textContent = fmtEur(totalHt);
    if (elCout) elCout.textContent = fmtEur(totalCost);
    if (elMarge) elMarge.textContent = `${marginPct.toFixed(1).replace(".", ",")} %`;
    if (elDelai) elDelai.textContent = `${weeks} sem.`;
    if (elVAlerts) {
      elVAlerts.innerHTML = alerts.map((a) => `<div class="cfg-alert ${a.type}">${a.text}</div>`).join("");
    }
    if (elList) {
      elList.innerHTML = lines.map(([l, a]) => `<li><span>${l}</span><span>${a}</span></li>`).join("");
    }

    renderVeloSvg(size.code);
  }

  document.querySelectorAll("[data-velo]").forEach((group) => {
    const key = group.dataset.velo;
    group.querySelectorAll(".choice").forEach((btn) => {
      btn.addEventListener("click", () => {
        if (btn.disabled) return;
        veloState[key] = btn.dataset.value;
        evaluateVelo();
      });
    });
  });

  const elVeloTaille = document.getElementById("velo-taille");
  if (elVeloTaille) {
    elVeloTaille.addEventListener("input", () => {
      veloState.taille = Number(elVeloTaille.value);
      evaluateVelo();
    });
  }

  document.querySelectorAll("[data-velo-acc]").forEach((cb) => {
    cb.addEventListener("change", () => {
      const code = cb.dataset.veloAcc;
      if (cb.checked) veloState.accessoires.add(code);
      else veloState.accessoires.delete(code);
      evaluateVelo();
    });
  });

  const veloResetBtn = document.getElementById("velo-reset");
  if (veloResetBtn) {
    veloResetBtn.addEventListener("click", () => {
      Object.assign(veloState, {
        usage: "route",
        taille: 175,
        cadre: "alu",
        couleur: "noir",
        transmission: "tra-105",
        roues: "rou-route-alu",
      });
      veloState.accessoires.clear();
      if (elVeloTaille) elVeloTaille.value = "175";
      document.querySelectorAll("[data-velo-acc]").forEach((cb) => { cb.checked = false; });
      evaluateVelo();
    });
  }

  evaluateVelo();

  /* =========================================================
   * 7. Company Activity Switcher (du général vers le spécifique BTP)
   * ======================================================= */
  const ACTIVITIES = {
    services: {
      specs: [
        ["Section de l'éditeur", "Client et prestation"],
        ["Adresse secondaire", "Lieu d'intervention (si renseigné)"],
        ["Facture d'avancement", "Facture d'avancement n°"],
        ["TVA & régime", "TVA normale ou franchise micro-entreprise (art. 293 B)"],
        ["Retenue de garantie", "Masquée (non applicable)"],
      ],
      mentions: [
        "Vocabulaire adapté aux petites entreprises, micro-entrepreneurs, forfaits et heures de prestation",
        "Gestion native de la franchise en base de TVA (art. 293 B du CGI) pour micro-entrepreneurs",
        "Échéancier de facturation sur commande (acomptes et factures intermédiaires)",
        "Conditions de paiement conformes art. L441-10, envoi Outlook / SMTP et Factur-X",
      ],
      starter: "Catalogue vide prêt pour vos prestations, forfaits et missions",
    },
    fabrication_vente: {
      specs: [
        ["Section de l'éditeur", "Client et livraison"],
        ["Adresse secondaire", "Lieu de livraison (si renseigné)"],
        ["Facture d'avancement", "Facture d'avancement n°"],
        ["Assurance", "Assurance professionnelle (facultative)"],
        ["Retenue de garantie", "Masquée (non applicable)"],
      ],
      mentions: [
        "Documents épurés pour le commerce, la fabrication et la vente de produits",
        "Éco-contributions (PMCB, DEEE, ameublement) en sous-lignes dédiées",
        "Catalogues fournisseurs FAB-DIS avec remises héritées par famille",
        "Produits configurables multi-critères (PC assemblé, vélo sur mesure…)",
      ],
      starter: "Informatique (PC assemblé), Cycles (Vélo sur mesure) ou catalogue vide",
    },
    btp: {
      specs: [
        ["Section de l'éditeur", "Client et lieu BTP"],
        ["Adresse secondaire", "Adresse du site d'intervention BTP"],
        ["Facture d'avancement", "Situation BTP n°"],
        ["Assurance", "Assurance professionnelle (garantie décennale)"],
        ["Retenue de garantie", "Proposée sur les devis et factures BTP"],
      ],
      mentions: [
        "Date de début et durée d'intervention BTP (alerte automatique si absente)",
        "Mentions réglementaires BTP, autoliquidation de TVA (code AE) et TVA réduite 10 % / 5,5 %",
        "Suivi des acomptes et factures d'avancement cumulées jusqu'au solde",
        "Contrôle de la garantie décennale dans les mentions société",
      ],
      starter: "BTP - articles, ouvrages composés et modèle BTP configurable",
    },
  };

  const activityTabs = document.querySelectorAll("[data-activity]");
  const activitySpecsEl = document.getElementById("activity-specs");
  const activityMentionsEl = document.getElementById("activity-mentions");
  const activityStarterEl = document.getElementById("activity-starter");

  function renderActivity(key) {
    const data = ACTIVITIES[key];
    if (!data || !activitySpecsEl || !activityMentionsEl || !activityStarterEl) return;

    activityTabs.forEach((tab) => {
      const active = tab.dataset.activity === key;
      tab.classList.toggle("is-active", active);
      tab.setAttribute("aria-selected", String(active));
    });

    activitySpecsEl.innerHTML = data.specs
      .map(([label, value]) => `<div class="kv-row"><dt>${label}</dt><dd>${value}</dd></div>`)
      .join("");

    activityMentionsEl.innerHTML = data.mentions.map((item) => `<li>${item}</li>`).join("");
    activityStarterEl.textContent = data.starter;
  }

  activityTabs.forEach((tab) => {
    tab.addEventListener("click", () => renderActivity(tab.dataset.activity));
  });
  renderActivity("services");

  /* =========================================================
   * 8. Factur-X Inspector Tabs + Copy XML button visibility
   * ======================================================= */
  const fxTabs = document.querySelectorAll("[data-fx]");
  const fxPanels = document.querySelectorAll("[data-fx-panel]");
  const fxCopyBtn = document.querySelector('[data-copy-target="fx-xml-source"]');

  fxTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.fx;
      fxTabs.forEach((t) => {
        const active = t.dataset.fx === target;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });
      fxPanels.forEach((p) => {
        p.classList.toggle("is-active", p.dataset.fxPanel === target);
      });
      if (fxCopyBtn) fxCopyBtn.hidden = target !== "xml";
    });
  });

  /* =========================================================
   * 9. Dual Start Switcher (Windows Artisans vs Dev Sources)
   * ======================================================= */
  const startTabs = document.querySelectorAll("[data-start-tab]");
  const startPanels = document.querySelectorAll("[data-start-panel]");

  startTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.startTab;
      startTabs.forEach((t) => {
        const active = t.dataset.startTab === target;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });
      startPanels.forEach((p) => {
        p.classList.toggle("is-active", p.dataset.startPanel === target);
      });
    });
  });

  /* =========================================================
   * 10. Copy-to-Clipboard Buttons (CLI + Factur-X XML)
   * ======================================================= */
  async function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
  }

  document.querySelectorAll("[data-copy-target]").forEach((btn) => {
    const initialLabel = btn.textContent;
    btn.addEventListener("click", async () => {
      const target = document.getElementById(btn.dataset.copyTarget);
      if (!target) return;
      try {
        await copyText(target.textContent.trim());
        btn.textContent = "Copié ✓";
        btn.classList.add("is-copied");
        setTimeout(() => {
          btn.textContent = initialLabel;
          btn.classList.remove("is-copied");
        }, 1800);
      } catch {
        // Silently ignore clipboard restrictions
      }
    });
  });

  /* =========================================================
   * 11. Scroll-Spy for Header Navigation + Subtle Scroll Reveal
   * ======================================================= */
  if (typeof IntersectionObserver !== "undefined") {
    const navLinks = [...document.querySelectorAll(".nav a[href^='#']")];
    const sectionMap = new Map();
    navLinks.forEach((link) => {
      const id = link.getAttribute("href").slice(1);
      const sec = document.getElementById(id);
      if (sec) sectionMap.set(sec, link);
    });

    if (sectionMap.size > 0) {
      const spyObserver = new IntersectionObserver(
        (entries) => {
          entries.forEach((entry) => {
            if (entry.isIntersecting) {
              navLinks.forEach((l) => l.classList.remove("is-active"));
              const activeLink = sectionMap.get(entry.target);
              if (activeLink) activeLink.classList.add("is-active");
            }
          });
        },
        { rootMargin: "-25% 0px -60% 0px", threshold: 0 },
      );
      sectionMap.forEach((_, sec) => spyObserver.observe(sec));
    }

    const prefersReduced =
      window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!prefersReduced) {
      const targets = document.querySelectorAll("main > section.section");
      if (targets.length) {
        targets.forEach((el) => el.setAttribute("data-reveal", ""));
        document.documentElement.classList.add("js-ready");
        const revealObserver = new IntersectionObserver(
          (entries, obs) => {
            entries.forEach((entry) => {
              if (entry.isIntersecting) {
                entry.target.classList.add("is-visible");
                obs.unobserve(entry.target);
              }
            });
          },
          { rootMargin: "0px 0px -8% 0px", threshold: 0.05 },
        );
        targets.forEach((el) => revealObserver.observe(el));
      }
    }
  }

  /* =========================================================
   * 13. Subtle Reading Progress Bar
   * ======================================================= */
  const progressBar = document.getElementById("scroll-progress");
  if (progressBar) {
    let ticking = false;
    const renderProgress = () => {
      const max = document.documentElement.scrollHeight - window.innerHeight;
      const ratio = max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0;
      progressBar.style.transform = `scaleX(${ratio})`;
      ticking = false;
    };
    window.addEventListener(
      "scroll",
      () => {
        if (!ticking) {
          ticking = true;
          requestAnimationFrame(renderProgress);
        }
      },
      { passive: true },
    );
    renderProgress();
  }
  /* =========================================================
   * 0. Light / Dark Theme Toggle (xdiagram style)
   * ======================================================= */
  const themeBtn = document.querySelector("[data-theme-toggle]");
  const resolveTheme = () => {
    const saved = document.documentElement.dataset.theme;
    if (saved === "light" || saved === "dark") return saved;
    try {
      if (window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches) return "dark";
    } catch {
      // ignore
    }
    return "light";
  };
  const syncThemeBtn = () => {
    if (!themeBtn) return;
    const mode = resolveTheme();
    themeBtn.dataset.mode = mode;
    themeBtn.setAttribute("aria-label", mode === "dark" ? "Passer en thème clair" : "Passer en thème sombre");
  };
  syncThemeBtn();
  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const next = resolveTheme() === "dark" ? "light" : "dark";
      document.documentElement.dataset.theme = next;
      try {
        localStorage.setItem("anvaya-site-theme", next);
      } catch {
        // ignore
      }
      syncThemeBtn();
    });
  }

  /* =========================================================
   * 13. Contact Page Form (mailto + copy message, 100% static)
   * ======================================================= */
  const contactForm = document.getElementById("contact-form");
  if (contactForm) {
    const elNom = document.getElementById("contact-nom");
    const elEmail = document.getElementById("contact-email");
    const elActivite = document.getElementById("contact-activite");
    const elSujet = document.getElementById("contact-sujet");
    const elMsg = document.getElementById("contact-message");
    const elErr = document.getElementById("contact-error");
    const elRes = document.getElementById("contact-result");
    const elMailto = document.getElementById("contact-mailto-link");
    const btnCopy1 = document.getElementById("contact-copy-msg");
    const btnCopy2 = document.getElementById("contact-copy-ready");

    // Pré-remplissage depuis support.html (?sujet=...&detail=...)
    try {
      const params = new URLSearchParams(window.location.search);
      const qSujet = params.get("sujet");
      const qDetail = params.get("detail");
      if (qSujet && elSujet) {
        const match = Array.from(elSujet.options).find((o) => o.value === qSujet);
        if (match) elSujet.value = match.value;
      }
      if (qDetail && elMsg && !elMsg.value) {
        elMsg.value = `Bonjour,\n\nJe souhaite des informations concernant : ${qDetail}.\n\n`;
      }
    } catch {
      // Ignorer si URLSearchParams indisponible
    }

    const buildContactPayload = () => {
      const nom = (elNom?.value || "").trim();
      const email = (elEmail?.value || "").trim();
      const activite = (elActivite?.value || "").trim();
      const sujet = (elSujet?.value || "Question générale").trim();
      const message = (elMsg?.value || "").trim();

      if (!nom) return { error: "Merci d'indiquer votre nom ou celui de votre entreprise." };
      if (!email || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
        return { error: "Merci d'indiquer une adresse email valide." };
      }
      if (message.length < 10) {
        return { error: "Merci de préciser votre message (au moins quelques mots)." };
      }

      const subject = `[anvaya] ${sujet} - ${nom}`;
      const body = [
        `Nom / Entreprise : ${nom}`,
        `Email : ${email}`,
        `Activité : ${activite}`,
        `Sujet : ${sujet}`,
        "",
        message,
      ].join("\n");
      const href = `mailto:contact@anvaya.fr?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
      return { subject, body, href };
    };

    const showErr = (msg) => {
      if (!elErr) return;
      elErr.textContent = msg || "";
      elErr.hidden = !msg;
    };

    const copyPayload = async (btn) => {
      const p = buildContactPayload();
      if (p.error) {
        showErr(p.error);
        if (elRes) elRes.hidden = true;
        return;
      }
      showErr("");
      try {
        await navigator.clipboard.writeText(`Destinataire : contact@anvaya.fr\nObjet : ${p.subject}\n\n${p.body}`);
        if (btn) {
          const orig = btn.textContent;
          btn.textContent = "Message copié ✓";
          setTimeout(() => {
            btn.textContent = orig;
          }, 1800);
        }
      } catch {
        // Fallback: open mailto confirmation panel
      }
      if (elMailto) elMailto.setAttribute("href", p.href);
      if (elRes) elRes.hidden = false;
    };

    contactForm.addEventListener("submit", (e) => {
      e.preventDefault();
      const p = buildContactPayload();
      if (p.error) {
        showErr(p.error);
        if (elRes) elRes.hidden = true;
        return;
      }
      showErr("");
      if (elMailto) elMailto.setAttribute("href", p.href);
      if (elRes) elRes.hidden = false;
      try {
        window.location.href = p.href;
      } catch {
        // Ignore in headless environments
      }
    });

    if (btnCopy1) btnCopy1.addEventListener("click", () => void copyPayload(btnCopy1));
    if (btnCopy2) btnCopy2.addEventListener("click", () => void copyPayload(btnCopy2));
  }

  /* =========================================================
   * 14. Artistic Margin Composition (Pourquoi anvaya existe)
   *     Randomly arranges coronavirus illustration + Bernhard Riemann
   *     + LaTeX/MathML Riemann zeta formulas in disjoint safe slots
   *     with bounding-box collision checking (0 overlap).
   * ======================================================= */
  const manifestoArt = document.getElementById("manifesto-art");
  if (manifestoArt) {
    const rand = (min, max) => min + Math.random() * (max - min);
    const pick = (arr) => arr[Math.floor(Math.random() * arr.length)];

    const FORMULES_ZETA = [
      // ζ(s) = Σ_{n=1}^∞ 1 / n^s (vedette)
      `<math display="block"><mi>&zeta;</mi><mo>(</mo><mi>s</mi><mo>)</mo><mo>=</mo><munderover><mo>&sum;</mo><mrow><mi>n</mi><mo>=</mo><mn>1</mn></mrow><mo>&infin;</mo></munderover><mfrac><mn>1</mn><msup><mi>n</mi><mi>s</mi></msup></mfrac></math>`,
      // ζ(s) = Π_p 1 / (1 - p^{-s})
      `<math display="block"><mi>&zeta;</mi><mo>(</mo><mi>s</mi><mo>)</mo><mo>=</mo><munder><mo>&prod;</mo><mrow><mi>p</mi><mtext>&#x2009;premier</mtext></mrow></munder><mfrac><mn>1</mn><mrow><mn>1</mn><mo>&minus;</mo><msup><mi>p</mi><mrow><mo>&minus;</mo><mi>s</mi></mrow></msup></mrow></mfrac></math>`,
      // ζ(1/2 + it) = 0
      `<math display="block"><mi>&zeta;</mi><mo>(</mo><mfrac><mn>1</mn><mn>2</mn></mfrac><mo>+</mo><mi>i</mi><mi>t</mi><mo>)</mo><mo>=</mo><mn>0</mn></math>`,
      // Re(s) = 1/2
      `<math display="block"><mi mathvariant="normal">Re</mi><mo>(</mo><mi>s</mi><mo>)</mo><mo>=</mo><mfrac><mn>1</mn><mn>2</mn></mfrac></math>`,
    ];

    const secondaires = FORMULES_ZETA.slice(1).sort(() => Math.random() - 0.5);

    // 5 créneaux strictement disjoints :
    // haut-droit (2020), haut-intérieur (coronavirus), milieu-droit (ζ), bas-droit (Riemann), bas-intérieur (formule)
    const SLOTS = [
      {
        kind: "portrait",
        src: "./guerre-2020.png",
        top: [3, 7],
        right: [2.5, 6.5],
        size: [110, 126],
        rot: [-5, 5],
        opacity: [0.38, 0.5],
      },
      {
        kind: "portrait",
        src: "./riemann.png",
        bottom: [2, 6],
        right: [2.5, 6.5],
        size: [112, 128],
        rot: [-5, 5],
        opacity: [0.38, 0.5],
      },
      {
        kind: "math",
        html: FORMULES_ZETA[0],
        top: [41, 46],
        right: [4, 10],
        size: [1.3, 1.52],
        rot: [-4, 4],
        opacity: [0.36, 0.5],
        warm: false,
      },
      {
        kind: "virus",
        src: "./covid-2020.webp",
        top: [10, 17],
        right: [17, 21],
        size: [66, 82],
        rot: [-22, 22],
        opacity: [0.3, 0.42],
        blur: 0,
        secondary: true,
      },
      {
        kind: "math",
        html: secondaires[0],
        bottom: [14, 22],
        right: [17, 22],
        size: [0.95, 1.15],
        rot: [-4, 4],
        opacity: [0.22, 0.34],
        warm: true,
        secondary: true,
      },
    ];

    const MARGE_PX = 16;
    const chevauche = (a, b) =>
      !(
        a.right + MARGE_PX <= b.left ||
        a.left >= b.right + MARGE_PX ||
        a.bottom + MARGE_PX <= b.top ||
        a.top >= b.bottom + MARGE_PX
      );

    manifestoArt.replaceChildren();
    const places = [];

    const placerPosition = (el, slot, fixe) => {
      if (slot.top) {
        const t = fixe ? (slot.top[0] + slot.top[1]) / 2 : rand(slot.top[0], slot.top[1]);
        el.style.top = `${t.toFixed(1)}%`;
      }
      if (slot.bottom) {
        const b = fixe ? (slot.bottom[0] + slot.bottom[1]) / 2 : rand(slot.bottom[0], slot.bottom[1]);
        el.style.bottom = `${b.toFixed(1)}%`;
      }
      const r = fixe ? (slot.right[0] + slot.right[1]) / 2 : rand(slot.right[0], slot.right[1]);
      el.style.right = `${r.toFixed(1)}%`;
    };

    const verifierEtPlacer = () => {
      const containerRect = manifestoArt.getBoundingClientRect();
      const hasLayout = containerRect.width > 0 && containerRect.height > 0;
      const rects = [];

      for (const { el, slot } of places) {
        el.hidden = false;
        let ok = true;
        if (hasLayout) {
          ok = false;
          for (let essai = 0; essai < 20; essai++) {
            placerPosition(el, slot, essai === 19);
            const rect = el.getBoundingClientRect();
            if (!rects.some((r) => chevauche(rect, r))) {
              rects.push(rect);
              ok = true;
              break;
            }
          }
          if (!ok && slot.secondary) {
            el.hidden = true;
          } else if (ok === false) {
            rects.push(el.getBoundingClientRect());
          }
        }
      }
    };

    for (const slot of SLOTS) {
      let el;
      if (slot.kind === "virus" || slot.kind === "portrait") {
        el = document.createElement("img");
        el.src = slot.src;
        el.alt = "";
        el.className = slot.kind === "portrait" ? "art-riemann" : "art-virus";
        el.style.width = `${Math.round(rand(slot.size[0], slot.size[1]))}px`;
        if (slot.blur > 0) {
          el.style.filter = `saturate(0.82) blur(${slot.blur}px)`;
        }
        el.addEventListener("load", verifierEtPlacer, { once: true });
      } else {
        el = document.createElement("div");
        el.className = slot.warm ? "art-math is-warm" : "art-math";
        el.innerHTML = slot.html;
        el.style.setProperty("--math-size", `${rand(slot.size[0], slot.size[1]).toFixed(2)}rem`);
      }

      const rot = Math.round(rand(slot.rot[0], slot.rot[1]));
      el.style.opacity = rand(slot.opacity[0], slot.opacity[1]).toFixed(2);
      el.style.setProperty("--rot", `${rot}deg`);
      el.style.setProperty("--drot", `${pick([-2, 2])}deg`);
      el.style.setProperty("--dx", `${Math.round(rand(-4, 4))}px`);
      el.style.setProperty("--dy", `${Math.round(rand(-4, 4))}px`);
      el.style.setProperty("--drift-dur", `${Math.round(rand(18, 28))}s`);

      placerPosition(el, slot, false);
      manifestoArt.appendChild(el);
      places.push({ el, slot });
    }

    verifierEtPlacer();
    window.addEventListener("resize", verifierEtPlacer, { passive: true });
  }
})();
